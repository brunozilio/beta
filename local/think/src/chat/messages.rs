use super::python::{self, Style};
use json::Value;

const TEXT_PARTS: [&str; 4] = ["text", "input_text", "output_text", "refusal"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub reasoning: String,
    pub calls: Vec<Call>,
    pub answers: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub id: Option<String>,
    pub name: String,
    pub arguments: Arguments,
}

#[derive(Clone, Debug)]
pub enum Arguments {
    Object(Vec<(String, Value)>),
    Text(String),
}

impl Message {
    fn new(role: Role, content: String) -> Self {
        Message {
            role,
            content,
            reasoning: String::new(),
            calls: Vec::new(),
            answers: None,
        }
    }

    fn filled(&self) -> bool {
        !self.content.is_empty() || !self.reasoning.is_empty() || !self.calls.is_empty()
    }
}

fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|value| **value != Value::Null)
}

fn part(part: &Value, at: usize) -> Result<String, String> {
    let kind = part.get("type").and_then(Value::as_str).unwrap_or_default();
    if !TEXT_PARTS.contains(&kind) {
        return Err(format!(
            "messages[{at}] holds a content part of type {kind:?}; this model reads text parts only"
        ));
    }
    let field = if kind == "refusal" { "refusal" } else { "text" };
    match present(part.get(field)) {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(format!(
            "messages[{at}] has a text part whose {field} is not a string"
        )),
    }
}

fn text(content: Option<&Value>, at: usize) -> Result<String, String> {
    match present(content) {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Array(parts)) => {
            let texts: Result<Vec<String>, String> =
                parts.iter().map(|item| part(item, at)).collect();
            Ok(texts?.concat())
        }
        Some(_) => Err(format!(
            "messages[{at}].content must be text or a list of text parts"
        )),
    }
}

fn merged(contents: &[String]) -> String {
    let filled = contents
        .iter()
        .map(String::as_str)
        .filter(|text| !text.is_empty());
    filled.collect::<Vec<_>>().join("\n\n")
}

fn arguments(value: Option<&Value>) -> Arguments {
    match present(value) {
        None => Arguments::Object(Vec::new()),
        Some(Value::String(text)) => {
            let stripped = python::strip(text);
            let source = if stripped.is_empty() { "{}" } else { stripped };
            match json::parse(source) {
                Ok(Value::Object(fields)) => Arguments::Object(fields),
                _ => Arguments::Text(text.clone()),
            }
        }
        Some(Value::Object(fields)) => Arguments::Object(fields.clone()),
        Some(other) => Arguments::Text(python::dumps(other, Style::Compact)),
    }
}

fn string(value: Option<&Value>, what: &str, at: usize) -> Result<Option<String>, String> {
    match present(value) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("messages[{at}].{what} must be a string")),
    }
}

fn call(call: &Value, at: usize) -> Result<Call, String> {
    let function = call.get("function");
    let name = function
        .and_then(|function| function.get("name"))
        .and_then(Value::as_str);
    let Some(name) = name else {
        return Err(format!(
            "messages[{at}] has a tool call without a function name; send {{\"function\": {{\"name\": ..., \"arguments\": ...}}}}"
        ));
    };
    Ok(Call {
        id: string(call.get("id"), "tool_calls[].id", at)?,
        name: name.to_string(),
        arguments: arguments(function.and_then(|function| function.get("arguments"))),
    })
}

fn reasoning(message: &Value, at: usize) -> Result<String, String> {
    if let Some(reasoning) = present(message.get("reasoning_content")) {
        return text(Some(reasoning), at);
    }
    Ok(message
        .get("reasoning")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string())
}

fn item(message: &Value, role: Role, at: usize) -> Result<Message, String> {
    let mut item = Message::new(role, text(message.get("content"), at)?);
    if role == Role::Assistant {
        item.reasoning = reasoning(message, at)?;
        if let Some(calls) = present(message.get("tool_calls")) {
            let Some(calls) = calls.as_array() else {
                return Err(format!("messages[{at}].tool_calls must be an array"));
            };
            item.calls = calls
                .iter()
                .map(|each| call(each, at))
                .collect::<Result<_, _>>()?;
        }
    }
    if role == Role::Tool {
        item.answers = string(message.get("tool_call_id"), "tool_call_id", at)?;
    }
    Ok(item)
}

fn role(message: &Value, at: usize) -> Result<Role, String> {
    match message.get("role").and_then(Value::as_str) {
        Some("system" | "developer") => Ok(Role::System),
        Some("user") => Ok(Role::User),
        Some("assistant") => Ok(Role::Assistant),
        Some("tool") => Ok(Role::Tool),
        other => Err(format!(
            "messages[{at}] has role {other:?}; use system, developer, user, assistant or tool"
        )),
    }
}

pub fn normalize(messages: Option<&Value>) -> Result<Vec<Message>, String> {
    let list = messages.and_then(Value::as_array).unwrap_or_default();
    if list.is_empty() {
        return Err("messages must be a non-empty array; send at least one user message".into());
    }
    let mut normalized: Vec<Message> = Vec::new();
    let mut leading: Option<(usize, Vec<String>)> = None;
    let (mut begun, mut user) = (false, false);
    for (at, message) in list.iter().enumerate() {
        let role = role(message, at)?;
        if role == Role::System {
            let content = text(message.get("content"), at)?;
            match leading.as_mut() {
                Some((_, contents)) => contents.push(content),
                None if !begun => {
                    leading = Some((normalized.len(), vec![content.clone()]));
                    normalized.push(Message::new(role, content));
                }
                None => normalized.push(Message::new(role, content)),
            }
            continue;
        }
        if let Some((index, contents)) = leading.take() {
            normalized[index].content = merged(&contents);
        }
        begun = true;
        user |= role == Role::User;
        normalized.push(item(message, role, at)?);
    }
    if !user {
        return Err("messages must include a user message".into());
    }
    Ok(unfolded(normalized))
}

fn incomplete(name: &str, text: String) -> Message {
    let function = Value::Object(vec![
        ("name".to_string(), Value::String(name.to_string())),
        ("arguments".to_string(), Value::String(text)),
    ]);
    let content = format!(
        "Incomplete tool call:\n{}",
        python::dumps(&function, Style::Spaced)
    );
    Message::new(Role::Assistant, content)
}

fn unfolded(messages: Vec<Message>) -> Vec<Message> {
    let mut result = Vec::with_capacity(messages.len());
    for mut message in messages {
        let text = |call: &Call| matches!(call.arguments, Arguments::Text(_));
        if !message.calls.iter().any(text) {
            result.push(message);
            continue;
        }
        let calls = std::mem::take(&mut message.calls);
        let mut current = message;
        for call in calls {
            let Arguments::Text(arguments) = call.arguments else {
                current.calls.push(call);
                continue;
            };
            if current.filled() {
                result.push(current);
            }
            result.push(incomplete(&call.name, arguments));
            current = Message::new(Role::Assistant, String::new());
        }
        if current.filled() {
            result.push(current);
        }
    }
    result
}

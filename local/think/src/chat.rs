mod messages;
mod python;
mod reply;
mod template;

use crate::tokens::{Part, Tokens};
use json::Value;

pub use reply::{Event, Reply};

pub const TAGS: [&str; 4] = ["<think>", "</think>", "<tool_call>", "</tool_call>"];
pub const STOPS: [&str; 2] = ["<|im_end|>", "<|endoftext|>"];

pub fn render(request: &Value) -> Result<Vec<Part>, String> {
    let request = scrubbed(request);
    let messages = messages::normalize(request.get("messages"))?;
    let tools = tools(request.get("tools"))?;
    Ok(template::render(&messages, &tools))
}

pub fn prompt(tokens: &Tokens, request: &Value) -> Result<Vec<u32>, String> {
    Ok(tokens.encode_parts(&render(request)?))
}

fn scrubbed(value: &Value) -> Value {
    let clean = |text: &str| text.replace('\0', "\u{FFFD}");
    match value {
        Value::String(text) => Value::String(clean(text)),
        Value::Array(items) => Value::Array(items.iter().map(scrubbed).collect()),
        Value::Object(fields) => {
            let fields = fields
                .iter()
                .map(|(key, item)| (clean(key), scrubbed(item)));
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

fn tool(tool: &Value, at: usize) -> Result<Value, String> {
    let Some(fields) = tool.as_object() else {
        return Err(format!("tools[{at}] must be an object"));
    };
    let typed = match tool.get("type") {
        None | Some(Value::Null) => {
            let rest = fields.iter().filter(|(key, _)| key != "type").cloned();
            let kind = ("type".to_string(), Value::String("function".to_string()));
            Value::Object(std::iter::once(kind).chain(rest).collect())
        }
        Some(Value::String(kind)) if kind == "function" => tool.clone(),
        Some(_) => {
            return Err(format!(
                "tools[{at}] is not a function tool; only those are supported"
            ));
        }
    };
    let name = typed
        .get("function")
        .and_then(|function| function.get("name"));
    if name.and_then(Value::as_str).is_none_or(str::is_empty) {
        return Err(format!("tools[{at}] needs a function object with a name"));
    }
    Ok(typed)
}

fn tools(value: Option<&Value>) -> Result<Vec<Value>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(list)) => {
            let names = list
                .iter()
                .filter_map(|tool| tool.get("function")?.get("name")?.as_str());
            let names: Vec<&str> = names.collect();
            if let Some(twice) = names
                .iter()
                .enumerate()
                .find(|(at, name)| names[..*at].contains(name))
            {
                return Err(format!(
                    "tool {} is declared twice; declare each once",
                    twice.1
                ));
            }
            list.iter()
                .enumerate()
                .map(|(at, item)| tool(item, at))
                .collect()
        }
        Some(_) => Err("tools must be an array of function tools".into()),
    }
}

#[cfg(test)]
mod tests;

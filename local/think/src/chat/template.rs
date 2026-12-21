use super::messages::{Arguments, Call, Message, Role};
use super::python::{self, Style};
use crate::tokens::Part;
use json::Value;

const SYSTEM: &str = "<|im_start|>system\nReasoning effort is set to off.";
const TOOLS_HEAD: &str = "\n\n# Tools\n\nYou may call one or more functions to assist with the user query.\n\nYou are provided with function signatures within <tools></tools> XML tags:\n<tools>\n";
const TOOLS_TAIL: &str = "</tools>\n\nIf you choose to call a function, use exactly this format:\n<tool_call>\n<function={function-name}>\n<parameter={parameter-name}>\n{parameter-value}\n</parameter>\n</function>\n</tool_call>";
const ANSWER: &str = "<|im_start|>assistant\n<think></think>";

#[derive(Default)]
struct Prompt {
    parts: Vec<Part>,
}

impl Prompt {
    fn template(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(Part::Template(last)) => last.push_str(text),
            _ => self.parts.push(Part::Template(text.to_string())),
        }
    }

    fn content(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(Part::Content(last)) => last.push_str(text),
            _ if text.is_empty() => {}
            _ => self.parts.push(Part::Content(text.to_string())),
        }
    }

    fn call(&mut self, call: &Call) {
        self.template("<tool_call>\n<function=");
        self.content(&call.name);
        self.template(">\n");
        let Arguments::Object(fields) = &call.arguments else {
            self.template("</function>\n</tool_call>");
            return;
        };
        for (key, value) in fields {
            self.template("<parameter=");
            self.content(key);
            self.template(">\n");
            match value {
                Value::String(text) => self.content(text),
                other => self.content(&python::dumps(other, Style::Spaced)),
            }
            self.template("\n</parameter>\n");
        }
        self.template("</function>\n</tool_call>");
    }

    fn turn(&mut self, message: &Message) {
        match message.role {
            Role::System | Role::User => {
                let role = if message.role == Role::System {
                    "system"
                } else {
                    "user"
                };
                self.template(&format!("<|im_start|>{role}\n"));
                self.content(&message.content);
                self.template("<|im_end|>\n");
            }
            Role::Assistant => {
                self.template("<|im_start|>assistant\n<think>");
                self.content(python::strip(&message.reasoning));
                self.template("</think>");
                self.content(python::strip(&message.content));
                for call in &message.calls {
                    self.call(call);
                }
                self.template("<|im_end|>\n");
            }
            Role::Tool => {
                self.template("<|im_start|>tool\n");
                self.content(&message.content);
                self.template("\n<|im_end|>\n");
            }
        }
    }
}

fn ordered(messages: &[Message]) -> Vec<&Message> {
    let mut order = Vec::with_capacity(messages.len());
    let mut pending: Vec<(Option<usize>, &Message)> = Vec::new();
    let mut ids: Vec<&str> = Vec::new();
    let mut unresolved = false;
    for message in messages.iter().map(Some).chain([None]) {
        if let Some(message) = message.filter(|message| message.role == Role::Tool) {
            let answers = message.answers.as_deref();
            let position = answers.and_then(|id| ids.iter().position(|call| *call == id));
            unresolved |= position.is_none();
            pending.push((position, message));
            continue;
        }
        if !unresolved {
            pending.sort_by_key(|(position, _)| *position);
        }
        order.extend(pending.drain(..).map(|(_, message)| message));
        unresolved = false;
        let Some(message) = message else {
            continue;
        };
        if message.role == Role::Assistant {
            ids = message
                .calls
                .iter()
                .filter_map(|call| call.id.as_deref())
                .collect();
        }
        order.push(message);
    }
    order
}

pub fn render(messages: &[Message], tools: &[Value]) -> Vec<Part> {
    let mut prompt = Prompt::default();
    prompt.template(SYSTEM);
    if !tools.is_empty() {
        prompt.template(TOOLS_HEAD);
        for tool in tools {
            prompt.content(&python::dumps(tool, Style::Spaced));
            prompt.template("\n");
        }
        prompt.template(TOOLS_TAIL);
    }
    prompt.template("<|im_end|>\n");
    for message in ordered(messages) {
        prompt.turn(message);
    }
    prompt.template(ANSWER);
    prompt.parts
}

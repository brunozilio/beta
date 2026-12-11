use super::rpc::{object, string, text};
use super::{CLIENT_CREDENTIALS, ENTERPRISE, EVENTS, MODERN, TASKS};
use json::Value;

pub fn empty() -> Value {
    object(Vec::new())
}

pub fn extensions() -> Value {
    let extensions = [TASKS, EVENTS, CLIENT_CREDENTIALS, ENTERPRISE].map(|name| (name, empty()));
    object(vec![("extensions", object(extensions.to_vec()))])
}

pub fn capabilities() -> Value {
    let elicitation = object(vec![("form", empty()), ("url", empty())]);
    super::rpc::with(&extensions(), vec![("elicitation", elicitation)])
}

pub fn client() -> Value {
    object(vec![
        ("name", string(sys::brand::name())),
        ("version", string(env!("CARGO_PKG_VERSION"))),
    ])
}

pub fn meta() -> Value {
    object(vec![
        ("io.modelcontextprotocol/protocolVersion", string(MODERN)),
        ("io.modelcontextprotocol/clientInfo", client()),
        ("io.modelcontextprotocol/clientCapabilities", capabilities()),
    ])
}

pub fn named_by(method: &str, params: &Value) -> String {
    let key = match method {
        "tools/call" | "prompts/get" => "name",
        "resources/read" => "uri",
        "tasks/get" | "tasks/update" | "tasks/cancel" => "taskId",
        _ => return String::new(),
    };
    let value = text(params, key);
    match value.bytes().all(|byte| (0x20..0x7f).contains(&byte)) {
        true => value.to_string(),
        false => format!("=?base64?{}?=", encoding::base64::encode(value.as_bytes())),
    }
}

use json::Value;
use std::sync::OnceLock;

pub const NAMES: [&str; 24] = [
    "request_access",
    "list_granted_applications",
    "screenshot",
    "zoom",
    "left_click",
    "double_click",
    "triple_click",
    "right_click",
    "middle_click",
    "left_click_drag",
    "mouse_move",
    "left_mouse_down",
    "left_mouse_up",
    "cursor_position",
    "scroll",
    "type",
    "key",
    "hold_key",
    "wait",
    "open_application",
    "switch_display",
    "read_clipboard",
    "write_clipboard",
    "computer_batch",
];

const READ_ONLY: [&str; 4] = [
    "list_granted_applications",
    "screenshot",
    "zoom",
    "cursor_position",
];

const DECLARED: &str = include_str!("../spec/tools.json");

pub fn declared() -> &'static [Value] {
    static TOOLS: OnceLock<Vec<Value>> = OnceLock::new();
    TOOLS.get_or_init(|| {
        json::parse(DECLARED)
            .ok()
            .and_then(|value| value.as_array().map(<[Value]>::to_vec))
            .unwrap_or_default()
    })
}

pub fn known(name: &str) -> bool {
    NAMES.contains(&name)
}

pub fn read_only(name: &str, input: &Value) -> bool {
    if name != "computer_batch" {
        return READ_ONLY.contains(&name);
    }
    let actions = input.get("actions").and_then(Value::as_array);
    actions.is_some_and(|actions| {
        actions.iter().all(|each| {
            let action = each.get("action").and_then(Value::as_str);
            action.is_some_and(|action| READ_ONLY.contains(&action))
        })
    })
}

#[cfg(test)]
mod tests;

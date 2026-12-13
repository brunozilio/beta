use json::Value;

use crate::session::Session;
use crate::spec;
use crate::value::{is_true, list, object, set, string, text};

const NEEDS_TAB: [&str; 14] = [
    "computer",
    "file_upload",
    "find",
    "form_input",
    "get_page_text",
    "javascript_tool",
    "navigate",
    "network_intercept",
    "read_console_messages",
    "read_network_requests",
    "read_page",
    "resize_window",
    "shortcuts_execute",
    "upload_image",
];

pub fn run(session: &Session, input: &Value) -> Value {
    let actions = list(input, "actions");
    if actions.is_empty() {
        return failed(
            Vec::new(),
            "`actions` must be a non-empty list of {name, input} items.",
        );
    }
    let total = actions.len();
    let mut content = Vec::new();
    for (index, action) in actions.iter().enumerate() {
        let position = format!("[{}/{total}]", index + 1);
        let name = text(action, "name");
        let input = action
            .get("input")
            .cloned()
            .unwrap_or(Value::Object(Vec::new()));
        if let Err(problem) = checked(name, &input) {
            content.push(part(format!("{position} {name}: {problem}")));
            return failed(content, &stopped(index, total));
        }
        let answer = session.dispatch(name, &input, false);
        content.extend(labelled(&position, name, &answer));
        if is_true(&answer, "isError") {
            return failed(content, &stopped(index, total));
        }
    }
    object(vec![
        ("content", Value::Array(content)),
        ("isError", Value::Bool(false)),
    ])
}

fn checked(name: &str, input: &Value) -> Result<(), String> {
    if name == "browser_batch" {
        return Err("browser_batch cannot be nested.".to_string());
    }
    if !spec::known(name) {
        return Err(format!("Unknown browser tool \"{name}\"."));
    }
    if input.as_object().is_none() {
        return Err("`input` must be an object with that tool's parameters.".to_string());
    }
    if NEEDS_TAB.contains(&name) && input.get("tabId").and_then(Value::as_f64).is_none() {
        return Err(format!(
            "{name} inside browser_batch requires an explicit tabId."
        ));
    }
    Ok(())
}

fn labelled(position: &str, name: &str, answer: &Value) -> Vec<Value> {
    let mut labelled_first = false;
    let mut out: Vec<Value> = list(answer, "content")
        .iter()
        .map(|part| {
            let mut part = part.clone();
            if !labelled_first && text(&part, "type") == "text" {
                labelled_first = true;
                let body = format!("{position} {name}: {}", text(&part, "text"));
                set(&mut part, "text", string(body));
            }
            part
        })
        .collect();
    if !labelled_first {
        out.insert(0, part(format!("{position} {name}: done")));
    }
    out
}

fn stopped(index: usize, total: usize) -> String {
    let left = total - index - 1;
    match left {
        0 => format!("Batch stopped at action {} of {total}.", index + 1),
        _ => format!(
            "Batch stopped at action {} of {total}; the remaining {left} action(s) did not run.",
            index + 1
        ),
    }
}

fn failed(mut content: Vec<Value>, message: &str) -> Value {
    content.push(part(message.to_string()));
    object(vec![
        ("content", Value::Array(content)),
        ("isError", Value::Bool(true)),
    ])
}

fn part(body: String) -> Value {
    object(vec![("type", string("text")), ("text", string(body))])
}

pub fn read_only(input: &Value, read_only_item: impl Fn(&str, &Value) -> bool) -> bool {
    let actions = list(input, "actions");
    !actions.is_empty()
        && actions.iter().all(|action| {
            let item = action.get("input").cloned().unwrap_or(Value::Null);
            read_only_item(text(action, "name"), &item)
        })
}

#[cfg(test)]
mod tests;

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
mod tests {
    use super::*;

    #[test]
    fn nesting_unknown_tools_and_missing_tabs_are_refused_before_running() {
        let parse = |text: &str| json::parse(text).unwrap();
        assert!(checked("browser_batch", &parse("{}")).is_err());
        assert!(checked("nope", &parse("{}")).is_err());
        assert!(checked("navigate", &parse(r#"{"url":"a.com"}"#)).is_err());
        assert!(checked("navigate", &parse(r#"{"url":"a.com","tabId":1}"#)).is_ok());
        assert!(checked("tabs_create_mcp", &parse("{}")).is_ok());
        assert!(checked("computer", &parse(r#""x""#)).is_err());
    }

    #[test]
    fn the_first_text_of_each_answer_is_labelled_and_images_kept_in_place() {
        let answer = json::parse(
            r#"{"content":[{"type":"text","text":"Clicked at (1, 2)"},{"type":"image","data":"AA","mimeType":"image/jpeg"}]}"#,
        )
        .unwrap();
        let parts = labelled("[1/2]", "computer", &answer);
        assert_eq!(text(&parts[0], "text"), "[1/2] computer: Clicked at (1, 2)");
        assert_eq!(text(&parts[1], "type"), "image");
        let bare = json::parse(r#"{"content":[{"type":"image","data":"AA"}]}"#).unwrap();
        assert_eq!(
            text(&labelled("[2/2]", "computer", &bare)[0], "text"),
            "[2/2] computer: done"
        );
        assert_eq!(
            stopped(0, 3),
            "Batch stopped at action 1 of 3; the remaining 2 action(s) did not run."
        );
    }
}

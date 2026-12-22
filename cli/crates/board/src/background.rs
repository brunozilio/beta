use crate::value::text;
use json::Value;

pub const EXITED: &str = "exited with status ";
const NOTHING: &str = "(no new output)";

fn input<'a>(item: &'a Value, name: &str) -> &'a str {
    item.get("input").map_or("", |input| text(input, name))
}

fn done(item: &Value, name: &str) -> bool {
    text(item, "kind") == "tool" && text(item, "name") == name && text(item, "status") == "done"
}

pub fn reads(item: &Value) -> Option<&str> {
    let id = match input(item, "task_id") {
        "" => input(item, "shell_id"),
        id => id,
    };
    (done(item, "TaskOutput") && !id.is_empty()).then_some(id)
}

fn starts(item: &Value, id: &str) -> bool {
    let told = text(item, "output").strip_prefix("Started ");
    let named = told.and_then(|told| told.strip_prefix(id));
    done(item, "Bash") && named.is_some_and(|rest| rest.starts_with(" in the background"))
}

pub fn read(items: &[Value]) -> Option<(String, String, bool)> {
    let last = items.last()?;
    let id = reads(last)?;
    let status = text(last, "output").lines().next()?.strip_prefix(EXITED)?;
    let from = items.iter().rposition(|item| starts(item, id))?;
    let polls = items[from..].iter().filter(|item| reads(item) == Some(id));
    let printed = polls.filter_map(|item| text(item, "output").split_once('\n'));
    let printed: Vec<&str> = printed
        .map(|(_, printed)| printed)
        .filter(|printed| *printed != NOTHING)
        .collect();
    let command = input(&items[from], "command").to_string();
    Some((command, printed.join("\n"), status == "0"))
}

#[cfg(test)]
mod tests;

use crate::value::{object, set, string, text};
use json::Value;
use std::fs;
use std::path::Path;

const BEFORE: usize = 2;
const AFTER: usize = 3;
const PLACED: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub start: usize,
    pub before: Vec<String>,
    pub after: Vec<String>,
}

pub fn place_of(content: &str, written: &str) -> Option<Place> {
    if written.is_empty() {
        return None;
    }
    let index = content.find(written)?;
    let all: Vec<&str> = content.split('\n').collect();
    let start = content[..index].split('\n').count();
    let end = start + written.split('\n').count() - 1;
    let some = |from: usize, to: usize| {
        let to = to.min(all.len());
        let kept = all.get(from.min(to)..to).unwrap_or_default();
        kept.iter().map(|line| line.to_string()).collect()
    };
    Some(Place {
        start,
        before: some((start - 1).saturating_sub(BEFORE), start - 1),
        after: some(end, end + AFTER),
    })
}

pub fn place(item: &mut Value, root: &Path) {
    let name = text(item, "name");
    let edited = matches!(name, "Edit" | "Write");
    if text(item, "kind") != "tool" || text(item, "status") != "done" || !edited {
        return;
    }
    let Some(input) = item.get("input") else {
        return;
    };
    let path = text(input, "file_path");
    if path.is_empty() {
        return;
    }
    let Ok(content) = fs::read_to_string(root.join(path)) else {
        return;
    };
    let found = match name {
        "Write" => Some(Place {
            start: 1,
            ..Place::default()
        }),
        _ => place_of(&content, text(input, "new_string")),
    };
    let Some(found) = found else {
        return;
    };
    let lines = |lines: &[String]| Value::Array(lines.iter().map(string).collect());
    let placed = object(vec![
        ("start", Value::Number(found.start as f64)),
        ("before", lines(&found.before)),
        ("after", lines(&found.after)),
    ]);
    set(item, "place", placed);
}

pub fn placed(items: &mut [Value], root: &Path) {
    let latest = items.iter_mut().rev().take(PLACED);
    for item in latest.filter(|item| item.get("place").is_none()) {
        place(item, root);
    }
}

#[cfg(test)]
mod tests;

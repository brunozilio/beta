use super::frames::{COUNTED, LAST, LEFT, MARKED, NOTE};
use crate::value::{set, string, text};
use json::Value;

fn numbered(line: &str, end: &str) -> bool {
    let rest = line.strip_prefix(COUNTED);
    let rest = rest.and_then(|rest| rest.strip_suffix(end));
    rest.is_some_and(|rest| rest.starts_with(|each: char| each.is_ascii_digit()))
}

pub(super) fn left_out(line: &str) -> bool {
    numbered(line, LEFT)
}

fn plain(words: &str) -> Option<String> {
    if !words.contains(NOTE) {
        return None;
    }
    let ours = |line: &&str| !line.starts_with(NOTE) && *line != LAST && !numbered(line, MARKED);
    Some(words.lines().filter(ours).collect::<Vec<_>>().join("\n"))
}

pub(super) fn bared(item: &mut Value) {
    let name = match text(item, "kind") {
        "tool" | "agent" => "output",
        "note" => "text",
        _ => return,
    };
    if let Some(words) = plain(text(item, name)) {
        set(item, name, string(words));
    }
}

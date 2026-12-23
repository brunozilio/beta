use crate::value::text;
use json::Value;

pub const FIELD: &str = "repeats";
const ERROR: &str = "error";
const RESULT: &str = "result";
const LEAST: usize = 12;

fn numbered(word: &str) -> bool {
    word.chars().count() >= LEAST && word.bytes().any(|byte| byte.is_ascii_digit())
}

fn plain(told: &str) -> String {
    let part = |each: char| !(each.is_alphanumeric() || each == '-' || each == '_');
    let words = told.split(part).filter(|word| !numbered(word));
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn asks(item: &Value) -> bool {
    matches!(text(item, "kind"), "user" | "verdict")
}

fn same(turn: &[Value], wanted: &str) -> bool {
    let is = |item: &Value, kind: &str| text(item, "kind") == kind;
    let failed = |item: &Value| is(item, ERROR) && plain(text(item, "text")) == wanted;
    turn.iter().any(failed) && !turn.iter().any(|item| is(item, RESULT))
}

pub fn repeats(items: &[Value]) -> Option<u64> {
    let last = items.last().filter(|item| text(item, "kind") == ERROR)?;
    let wanted = plain(text(last, "text"));
    let turns = items.rsplit(asks);
    Some(turns.take_while(|turn| same(turn, &wanted)).count() as u64)
}

#[cfg(test)]
mod tests;

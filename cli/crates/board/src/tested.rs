use crate::value::{cut, figure, object, string};
use json::Value;

const NAMED: [&str; 4] = ["test", "spec", "check", "jest"];
const COMMAND: usize = 200;
const CARGO: [&str; 2] = ["test", "result:"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    pub passed: Option<u64>,
    pub failed: Option<u64>,
}

fn number(word: &str) -> Option<u64> {
    let whole = word.trim_matches(|each: char| "(),;:|[]".contains(each));
    let digits = whole.bytes().all(|each| each.is_ascii_digit());
    digits.then(|| whole.parse().ok()).flatten()
}

fn kind(word: &str) -> Option<bool> {
    let word = word.trim_matches(|each: char| !each.is_alphabetic());
    match word.to_lowercase().as_str() {
        "passed" | "passing" | "pass" => Some(true),
        "failed" | "failing" | "fail" => Some(false),
        _ => None,
    }
}

fn add(counted: &mut Counted, passed: bool, count: u64) {
    let slot = if passed {
        &mut counted.passed
    } else {
        &mut counted.failed
    };
    *slot = Some(slot.unwrap_or(0) + count);
}

pub fn line(text: &str) -> Counted {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut counted = Counted::default();
    for pair in words.windows(2) {
        if let (Some(count), Some(passed)) = (number(pair[0]), kind(pair[1])) {
            add(&mut counted, passed, count);
        } else if let (true, Some(count)) = (matches!(pair[0], "pass" | "fail"), number(pair[1])) {
            add(&mut counted, pair[0] == "pass", count);
        }
    }
    counted
}

fn cargo(output: &str) -> Option<Counted> {
    let mut whole = Counted::default();
    let lines = output
        .lines()
        .filter(|each| each.split_whitespace().take(2).eq(CARGO));
    for each in lines {
        let counted = line(each);
        add(&mut whole, true, counted.passed.unwrap_or(0));
        add(&mut whole, false, counted.failed.unwrap_or(0));
    }
    whole.passed.is_some().then_some(whole)
}

pub fn counted(output: &str) -> Option<Counted> {
    if let Some(whole) = cargo(output) {
        return Some(whole);
    }
    let lines: Vec<&str> = output.lines().collect();
    let found = lines.iter().rposition(|each| line(each).passed.is_some())?;
    let mut counted = line(lines[found]);
    if counted.failed.is_none() {
        let after = lines[found + 1..].iter().map(|each| line(each).failed);
        counted.failed = after.flatten().next();
    }
    Some(counted)
}

pub fn outcome(command: &str, output: &str, ok: bool) -> Option<Value> {
    let lowered = command.to_lowercase();
    if !NAMED.iter().any(|word| lowered.contains(word)) {
        return None;
    }
    let counted = counted(output)?;
    Some(object(vec![
        ("passed", figure(counted.passed.unwrap_or(0))),
        ("failed", figure(counted.failed.unwrap_or(0))),
        ("ok", Value::Bool(ok)),
        (
            "command",
            string(cut(command.lines().next().unwrap_or(""), COMMAND)),
        ),
    ]))
}

#[cfg(test)]
mod tests;

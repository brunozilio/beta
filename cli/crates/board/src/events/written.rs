use super::Folded;
use crate::card::spoken;
use crate::remembering::{Passed, fact, noted, parted, passed, reply};
use crate::value::{said, set, string, text};
use json::Value;

fn kept(folded: &mut Folded, passed: &mut Passed) {
    for fact in passed.facts.drain(..) {
        noted(&mut folded.facts, fact);
    }
    for reply in passed.replies.drain(..) {
        if !folded.replies.contains(&reply) {
            folded.replies.push(reply);
        }
    }
}

fn last(items: &mut [Value]) -> Option<&mut Value> {
    items.last_mut().filter(|last| text(last, "kind") == "text")
}

pub fn streamed(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let fresh = format!("{}{}", folded.held, said(event.get("text")));
    let last = last(items);
    let before = last.as_ref().map_or("", |last| text(last, "text"));
    let mut passed = passed(before, &fresh);
    kept(folded, &mut passed);
    folded.held = passed.held;
    if passed.shown == before {
        return false;
    }
    match last {
        Some(last) => set(last, "text", string(passed.shown)),
        None => items.push(spoken("text", &passed.shown)),
    }
    true
}

pub fn released(items: &mut Vec<Value>, folded: &mut Folded) -> bool {
    let held = std::mem::take(&mut folded.held);
    if let Some(fact) = fact(&held) {
        noted(&mut folded.facts, fact);
        return false;
    }
    if let Some(reply) = reply(&held) {
        folded.replies.push(reply);
        return false;
    }
    if held.trim().is_empty() {
        return false;
    }
    match last(items) {
        Some(last) => {
            let whole = format!("{}{held}", text(last, "text"));
            set(last, "text", string(whole));
        }
        None => items.push(spoken("text", &held)),
    }
    true
}

pub fn answered(words: &str, folded: &mut Folded) -> String {
    let mut passed = parted(words);
    kept(folded, &mut passed);
    passed.shown
}

use super::Folded;
use crate::card::spoken;
use crate::remembering::{fact, noted, parted, passed};
use crate::value::{said, set, string, text};
use json::Value;

fn last(items: &mut [Value]) -> Option<&mut Value> {
    items.last_mut().filter(|last| text(last, "kind") == "text")
}

pub fn streamed(items: &mut Vec<Value>, event: &Value, folded: &mut Folded) -> bool {
    let fresh = format!("{}{}", folded.held, said(event.get("text")));
    let last = last(items);
    let before = last.as_ref().map_or("", |last| text(last, "text"));
    let passed = passed(before, &fresh);
    folded.held = passed.held;
    for fact in passed.facts {
        noted(&mut folded.facts, fact);
    }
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
    let (shown, facts) = parted(words);
    for fact in facts {
        noted(&mut folded.facts, fact);
    }
    shown
}

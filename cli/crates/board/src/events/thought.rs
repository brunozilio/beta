use crate::card::item;
use crate::machine::now;
use crate::value::{figure, holds, said, set, string, text, whole};
use json::Value;

const LONGEST: usize = 20_000;

fn running(item: &Value) -> bool {
    text(item, "kind") == "thought" && text(item, "status") == "running"
}

fn ended(thought: &mut Value) {
    let began = whole(thought, "at").map_or(0, |at| at.max(0) as u64);
    set(thought, "status", string("done"));
    set(thought, "took", figure(now().saturating_sub(began)));
}

pub fn settle(items: &mut [Value]) {
    items
        .iter_mut()
        .filter(|item| running(item))
        .for_each(ended);
}

pub fn close(items: &mut Vec<Value>) -> bool {
    let Some(at) = items.iter().rposition(running) else {
        return false;
    };
    if text(&items[at], "text").trim().is_empty() {
        items.remove(at);
        return true;
    }
    ended(&mut items[at]);
    true
}

pub fn thinking(items: &mut Vec<Value>, event: &Value) -> bool {
    let piece = said(event.get("text"));
    let last = holds(event.get("last"));
    let open = items.last().is_some_and(running);
    if !open && piece.is_empty() {
        return false;
    }
    if !open {
        let fields = vec![("text", string("")), ("status", string("running"))];
        items.push(item("thought", fields));
    }
    if let Some(thought) = items.last_mut() {
        let kept = text(thought, "text");
        let room = LONGEST.saturating_sub(kept.chars().count());
        let whole = format!("{kept}{}", piece.chars().take(room).collect::<String>());
        set(thought, "text", string(whole));
    }
    if last {
        close(items);
    }
    true
}

#[cfg(test)]
mod tests;

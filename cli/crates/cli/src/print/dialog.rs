use super::front::{Printer, object, text};
use super::inbox::Waited;
use super::talk::Said;
use commands::Seen;
use json::Value;
use std::io::Write;
use std::time::Duration;

pub const POLL: Duration = Duration::from_millis(300);

pub fn texts(lines: &[&str]) -> Value {
    Value::Array(lines.iter().map(|line| text(line)).collect())
}

pub fn index(value: &Value, count: usize) -> Option<usize> {
    let number = value.as_f64()?;
    let whole = number >= 0.0 && number.fract() == 0.0 && number < count as f64;
    whole.then_some(number as usize)
}

pub fn turned(value: &Value, count: usize, turns: &[bool]) -> Option<(usize, isize)> {
    if let Some(at) = index(value, count) {
        return Some((at, 0));
    }
    let at = index(value.get("index")?, count)?;
    let delta = value.get("delta").and_then(Value::as_f64).unwrap_or(0.0);
    if delta.abs() < 0.5 {
        return Some((at, 0));
    }
    if !turns.get(at).copied().unwrap_or(false) {
        return None;
    }
    Some((at, if delta < 0.0 { -1 } else { 1 }))
}

fn given(reply: Value) -> Option<Value> {
    if matches!(reply.get("closed"), Some(Value::Bool(true))) {
        return None;
    }
    reply
        .get("value")
        .cloned()
        .filter(|value| *value != Value::Null)
}

impl<W: Write + Send> Printer<W> {
    pub(super) fn opened(&self, kind: &str, fields: Vec<(&str, Value)>) -> u64 {
        let id = self.number();
        let mut shown = vec![
            ("type", text("dialog")),
            ("id", Value::Number(id as f64)),
            ("kind", text(kind)),
        ];
        shown.extend(fields);
        self.tell(object(shown));
        id
    }

    pub(super) fn closed(&self, id: u64, changed: bool) {
        let mut shown = vec![
            ("type", text("dialog_closed")),
            ("id", Value::Number(id as f64)),
        ];
        if changed {
            shown.push(("changed", Value::Bool(true)));
        }
        self.tell(object(shown));
    }

    pub(super) fn answered(&self, id: u64) -> Option<Value> {
        let Some(inbox) = self.inbox() else {
            self.closed(id, false);
            return None;
        };
        match inbox.reply(id) {
            Some(reply) => given(reply),
            None => {
                self.closed(id, false);
                None
            }
        }
    }

    pub(super) fn dialog(&self, kind: &str, fields: Vec<(&str, Value)>) -> Option<Value> {
        let id = self.opened(kind, fields);
        self.answered(id)
    }

    pub(super) fn picked(
        &self,
        kind: &str,
        fields: Vec<(&str, Value)>,
        count: usize,
    ) -> Option<usize> {
        self.dialog(kind, fields)
            .and_then(|value| index(&value, count))
    }

    pub(super) fn watched(
        &self,
        (kind, fields): (&str, Vec<(&str, Value)>),
        count: usize,
        changed: &mut dyn FnMut() -> bool,
    ) -> Seen {
        let id = self.opened(kind, fields);
        let Some(inbox) = self.inbox() else {
            self.closed(id, false);
            return Seen::Closed;
        };
        loop {
            match inbox.waited(id, POLL) {
                Waited::Reply(reply) => {
                    let picked = given(reply).and_then(|value| index(&value, count));
                    return picked.map_or(Seen::Closed, Seen::Picked);
                }
                Waited::Ended => {
                    self.closed(id, false);
                    return Seen::Closed;
                }
                Waited::Pending if changed() => {
                    self.closed(id, true);
                    return Seen::Changed;
                }
                Waited::Pending => {}
            }
        }
    }

    pub(super) fn sign_in_said(&self, id: u64) -> Waited {
        let Some(inbox) = self.inbox() else {
            return Waited::Ended;
        };
        match inbox.waited(id, POLL) {
            Waited::Reply(reply) => given(reply).map_or(Waited::Ended, Waited::Reply),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests;

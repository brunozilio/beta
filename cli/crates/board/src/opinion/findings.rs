use crate::board::Board;
use crate::card::Card;
use crate::machine::now;
use crate::opinion::KEY;
use crate::people::Person;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks;
use crate::threads::{Changed, changed, matched, raised};
use crate::value::{figure, list, set, string, text, whole, within};
use json::Value;

const ID: usize = 64;
const GONE: &str = "that point of the second opinion is gone; reload the review";
const MOVED: &str = "that code changed since the second opinion; ask again";
const ACT: &str = "send, ignore or bring back a point of the second opinion";

fn within_findings<T>(card: &mut Card, work: impl FnOnce(&mut Vec<Value>) -> T) -> Option<T> {
    let held = within(&mut card.0, KEY).filter(|held| text(held, "state") == "done")?;
    match within(held, "findings") {
        Some(Value::Array(findings)) => Some(work(findings)),
        _ => None,
    }
}

fn finding<T>(card: &mut Card, id: &str, work: impl FnOnce(&mut Value) -> T) -> Result<T, Refused> {
    let done = within_findings(card, |findings| {
        findings
            .iter_mut()
            .find(|each| text(each, "id") == id)
            .map(work)
    });
    done.flatten().ok_or_else(|| refuse(404, GONE))
}

pub fn followed(card: &mut Card, diff: &str) -> bool {
    let open = card
        .0
        .get(KEY)
        .map_or(&[][..], |held| list(held, "findings"));
    if open.is_empty() {
        return false;
    }
    let lines = changed(diff);
    let follow = |each: &mut Value| {
        let line = whole(each, "line").map_or(0, i64::unsigned_abs);
        let place = (text(each, "path"), text(each, "side"), text(each, "code"));
        let now = matched(&lines, place, line);
        let gone = Value::Bool(now.is_none());
        let moved = now.is_some_and(|now| now != line) || each.get("gone") != Some(&gone);
        set(each, "line", figure(now.unwrap_or(line)));
        set(each, "gone", gone);
        moved
    };
    let moved = within_findings(card, |findings| {
        findings
            .iter_mut()
            .map(follow)
            .filter(|moved| *moved)
            .count()
    });
    moved.is_some_and(|moved| moved > 0)
}

fn raise(card: &mut Card, id: &str, lines: &[Changed], person: &Person) -> Result<String, Refused> {
    let found = finding(card, id, |found| found.clone())?;
    if text(&found, "state") != "open" {
        return Err(refuse(409, GONE));
    }
    let place = (
        text(&found, "path"),
        text(&found, "side"),
        text(&found, "code"),
    );
    let near = whole(&found, "line").map_or(0, i64::unsigned_abs);
    let line = matched(lines, place, near).ok_or_else(|| refuse(409, MOVED))?;
    let line = Changed {
        path: place.0.to_string(),
        side: if place.1 == "old" { "old" } else { "new" },
        line,
        text: place.2.to_string(),
    };
    let words = [text(&found, "title"), text(&found, "detail")].join("\n");
    let model = card
        .0
        .get(KEY)
        .map_or("", |held| text(held, "model"))
        .to_string();
    let thread = raised(card, person, &line, (words.trim(), &model), now())?;
    finding(card, id, |found| {
        set(found, "state", string("sent"));
        set(found, "thread", string(&thread));
    })?;
    Ok(thread)
}

fn put_away(card: &mut Card, id: &str, (from, to): (&str, &str)) -> Result<(), Refused> {
    finding(card, id, |found| {
        if text(found, "state") == from {
            set(found, "state", string(to));
        }
    })
}

impl Board {
    fn fixed(&self, call: &Call, card: &Card, id: &str) -> Told {
        let lines = changed(&tasks::changes(&self.flow.programs, card));
        let store = &self.flow.store;
        let raised = store.edit(call.id, |card| raise(card, id, &lines, call.person));
        let thread = raised.ok_or_else(|| refuse(404, GONE))??;
        store.put(call.id);
        let card = store.get(call.id).ok_or_else(|| refuse(404, GONE))?;
        self.sent_threads(call, &card, (Some(&thread), false))
    }

    pub(super) fn found_call(&self, call: &Call, card: &Card) -> Told {
        let id = text(&call.body, "finding");
        if id.is_empty() || id.len() > ID {
            return Err(refuse(400, GONE));
        }
        let away = match text(&call.body, "act") {
            "fix" => return self.fixed(call, card, id),
            "ignore" => ("open", "ignored"),
            "restore" => ("ignored", "open"),
            _ => return Err(refuse(400, ACT)),
        };
        let done = self
            .flow
            .store
            .edit(call.id, |card| put_away(card, id, away));
        done.ok_or_else(|| refuse(404, GONE))??;
        self.flow.store.put(call.id);
        self.after(call, Ok(()))
    }
}

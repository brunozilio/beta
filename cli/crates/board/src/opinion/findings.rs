use crate::board::Board;
use crate::card::Card;
use crate::concluding::concluded;
use crate::machine::now;
use crate::opinion::{KEY, mending};
use crate::people::Person;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks;
use crate::threads::{Changed, added, changed, matched, raised};
use crate::value::{figure, holds, list, set, string, text, whole, within};
use json::Value;

const ID: usize = 64;
const GONE: &str = "that point is gone; reload the review";
const MOVED: &str = "that code changed since it was read; ask again";
const ACT: &str = "send, answer, ignore or bring back a point of the second opinion";

fn within_findings<T>(card: &mut Card, work: impl FnOnce(&mut Vec<Value>) -> T) -> Option<T> {
    let held = within(&mut card.0, KEY).filter(|held| text(held, "state") == "done")?;
    let done = match within(held, "findings") {
        Some(Value::Array(findings)) => work(findings),
        _ => return None,
    };
    mending::mirrored(card);
    Some(done)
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
    if open.is_empty() || card.is("column", "done") {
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

pub fn raise_open(
    card: &mut Card,
    diff: &str,
    (lines, wanted): (&[Changed], fn(&Value) -> bool),
    person: &Person,
) -> Result<Vec<String>, Refused> {
    let mut changed = card.clone();
    followed(&mut changed, diff);
    let held = changed.0.get(KEY);
    let open: Vec<String> = held
        .map_or(&[][..], |held| list(held, "findings"))
        .iter()
        .filter(|each| text(each, "state") == "open" && !holds(each.get("gone")))
        .filter(|each| wanted(each))
        .map(|each| text(each, "id").to_string())
        .collect();
    if open.is_empty() {
        return Err(refuse(409, MOVED));
    }
    let raised = open
        .iter()
        .map(|id| raise(&mut changed, id, lines, person))
        .collect::<Result<Vec<String>, Refused>>()?;
    *card = changed;
    Ok(raised)
}

fn put_away(card: &mut Card, id: &str, (from, to): (&str, &str)) -> Result<(), Refused> {
    finding(card, id, |found| {
        if text(found, "state") == from {
            set(found, "state", string(to));
        }
    })
}

impl Board {
    fn fixed(&self, call: &Call, card: &Card, id: Option<&str>) -> Told {
        let diff = tasks::changes(&self.flow.programs, card);
        let lines = changed(&diff);
        let store = &self.flow.store;
        let raised = store.edit(call.id, |card| {
            let raised = match id {
                Some(id) => raise(card, id, &lines, call.person).map(|thread| vec![thread]),
                None => raise_open(card, &diff, (&lines, |_| true), call.person),
            }?;
            mending::sent(card, call.person);
            Ok::<_, Refused>(raised)
        });
        let threads = raised.ok_or_else(|| refuse(404, GONE))??;
        store.put(call.id);
        let handed = self.flow.hands(call.id, &threads, call.person);
        handed.map_err(|why| refuse(400, &why))?;
        self.after(call, Ok(()))
    }

    fn talked_back(&self, call: &Call, card: &Card, id: &str) -> Told {
        let lines = changed(&tasks::changes(&self.flow.programs, card));
        let store = &self.flow.store;
        let done = store.edit(call.id, |card| {
            let mut changed = card.clone();
            let thread = raise(&mut changed, id, &lines, call.person)?;
            added(&mut changed, call.person, &thread, text(&call.body, "text"))?;
            *card = changed;
            Ok::<_, Refused>(())
        });
        done.ok_or_else(|| refuse(404, GONE))??;
        store.put(call.id);
        self.after(call, Ok(()))
    }

    pub(super) fn found_call(&self, call: &Call, card: &Card) -> Told {
        if text(&call.body, "act") == "fixall" {
            return self.fixed(call, card, None);
        }
        let id = text(&call.body, "finding");
        if id.is_empty() || id.len() > ID {
            return Err(refuse(400, GONE));
        }
        let away = match text(&call.body, "act") {
            "fix" => return self.fixed(call, card, Some(id)),
            "reply" => return self.talked_back(call, card, id),
            "ignore" => ("open", "ignored"),
            "restore" => ("ignored", "open"),
            _ => return Err(refuse(400, ACT)),
        };
        let done = self.flow.store.edit(call.id, |card| {
            put_away(card, id, away).map(|()| concluded(card))
        });
        let claim = done.ok_or_else(|| refuse(404, GONE))??;
        self.flow.store.put(call.id);
        self.flow.opening(call.id, claim);
        self.after(call, Ok(()))
    }
}

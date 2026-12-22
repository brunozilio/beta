use crate::card::{Card, LEFT, spoken};
use crate::due::owed;
use crate::flow::Flow;
use crate::people::Person;
use crate::prompts::AFTER;
use crate::queue::{HELD, author, authored};
use crate::resuming::CARRY_ON;
use crate::runner::commanded;
use crate::showing::marked_note;
use crate::starting::{starts, unheard};
use crate::value::{holds, list, object, string, text};
use access::Role;
use json::Value;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};

const ASKED: &str = "askedBy";
const FIELD: &str = "interrupted";
const ABOUT: &str = "restart";
const RESTARTED: &str = "The server restarted";
const AT_ONCE: usize = 2;
const IN_A_ROW: usize = 5;

#[derive(Default)]
pub struct Interrupted(Mutex<Vec<String>>);

impl Interrupted {
    fn held(&self) -> MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn waits(card: &Card) -> bool {
    card.0.get(FIELD).is_some_and(|held| *held != Value::Null)
}

pub fn asked_by(card: &mut Card, by: &Person) {
    card.set(ASKED, object(vec![("by", author(by))]));
}

fn is(item: &Value, kind: &str) -> bool {
    text(item, "kind") == kind
}

fn told(item: &Value) -> bool {
    is(item, "user") || is(item, "verdict")
}

fn restart(item: &Value) -> bool {
    is(item, "note") && text(item, "about") == ABOUT
}

fn since(items: &[Value], found: impl Fn(&Value) -> bool) -> &[Value] {
    let from = items.iter().rposition(found).map_or(0, |at| at + 1);
    items.get(from..).unwrap_or_default()
}

fn asks(item: &Value) -> bool {
    let left = matches!(text(item, "status"), "pending" | "expired" | "closed");
    left && (is(item, "ask") || is(item, "dialog"))
}

fn moved(card: &Card, cut: &Value) -> bool {
    let at = |value: &Value| value.get("at").and_then(Value::as_f64).unwrap_or(0.0);
    let last = list(&card.0, "stays").last();
    last.is_some_and(|stay| at(stay) > at(cut))
}

fn put_away(card: &Card) -> bool {
    let began = !card.text("session").is_empty() || !card.text("worktree").is_empty();
    card.is("column", "done") || (card.is("column", "backlog") && began)
}

fn stopped(card: &Card) -> bool {
    holds(card.0.get(HELD)) || card.is("planState", "pending")
}

fn commands(items: &[Value]) -> bool {
    let works = |item: &Value| is(item, "tool") || is(item, "text");
    let said = items.iter().rfind(|item| told(item));
    let command = said.is_some_and(|item| commanded(text(item, "text")));
    command && !since(items, told).iter().any(works)
}

fn worked(items: &[Value]) -> bool {
    let done = |item: &Value| is(item, "tool") && text(item, "status") == "done";
    items.iter().any(done)
}

fn fresh(items: &[Value]) -> bool {
    let turn = since(items, |item| told(item) || is(item, "result"));
    let resumed = turn.iter().filter(|item| restart(item)).count();
    resumed == 0 || (resumed < IN_A_ROW && worked(since(turn, restart)))
}

fn goes_on(card: &Card) -> bool {
    let Some((cut, before)) = card.items().split_last() else {
        return false;
    };
    let left = card.is("state", "failed") && is(cut, "error") && text(cut, "text") == LEFT;
    let person = stopped(card) || put_away(card) || moved(card, cut);
    let waited = since(before, told).iter().any(asks) || commands(before);
    left && !person && !waited && fresh(before)
}

fn marked(card: &mut Card) {
    let note = marked_note(ABOUT, RESTARTED);
    let held = vec![
        ("note", string(text(&note, "id"))),
        ("column", string(card.text("column"))),
    ];
    card.items_with(|items| {
        items.pop();
        items.push(note);
    });
    card.set(FIELD, object(held));
    card.say("state", "idle");
}

fn untouched(card: &Card) -> bool {
    let held = card.0.get(FIELD).unwrap_or(&Value::Null);
    let named = |item: &Value| text(item, "id") == text(held, "note");
    let seen = |item: &Value| is(item, "pull") && text(item, "event") != "opened";
    card.items().iter().any(named)
        && since(card.items(), named).iter().all(seen)
        && card.is("state", "idle")
        && card.is("column", text(held, "column"))
        && !stopped(card)
}

fn given_up(card: &mut Card) {
    let held = card.0.get(FIELD).cloned().unwrap_or(Value::Null);
    let note = text(&held, "note");
    card.items_with(|items| items.retain(|item| text(item, "id") != note));
    card.set(FIELD, Value::Null);
    card.say("state", "failed");
    card.push(spoken("error", LEFT));
}

fn owned(card: &Card) -> Option<Person> {
    let owner = card.0.get("owner").filter(|owner| holds(Some(owner)))?;
    Some(authored(&object(vec![("by", owner.clone())])))
}

fn asker(card: &Card) -> Person {
    let asked = card.0.get(ASKED).filter(|asked| holds(Some(asked)));
    let asked = asked.map(authored).or_else(|| owned(card));
    asked.unwrap_or_else(Person::server)
}

fn unstarted(card: &Card) -> bool {
    matches!(card.text("column"), "backlog" | "planning")
        && card.text("session").is_empty()
        && !unheard(card)
        && !card.items().iter().any(told)
}

impl Flow {
    pub(crate) fn interrupted(&self) -> Vec<String> {
        let all = self.store.all().into_iter();
        let found = all.filter(|card| waits(card) || goes_on(card));
        found.map(|card| card.id().to_string()).collect()
    }

    pub(crate) fn carries_on(&self, cut: Vec<String>) {
        for id in cut {
            let Ok(card) = self.card(&id) else {
                continue;
            };
            if !waits(&card) {
                if self.carrier(&card).is_none() {
                    continue;
                }
                self.store.changed((&id, false), marked);
            }
            self.interrupted.held().push(id);
        }
        self.carry_on();
    }

    fn carrier(&self, card: &Card) -> Option<Person> {
        let folder = card.text("worktree");
        if !folder.is_empty() && !Path::new(folder).is_dir() {
            return None;
        }
        let now = |given: Person| {
            let role = self.role_now((&given.id, given.role));
            let role = role.filter(|role| *role > Role::Viewer)?;
            Some(Person { role, ..given })
        };
        if let Some(owner) = owned(card) {
            now(owner)?;
        }
        self.lent_for(card.id()).ok()?;
        now(asker(card))
    }

    pub(crate) fn carry_on(&self) {
        let mut held = self.interrupted.held();
        if held.is_empty() || self.runner.stopping.load(Ordering::SeqCst) {
            return;
        }
        let works = |card: &&Card| card.is("state", "running") || starts(card);
        let count = |cards: &[Card]| cards.iter().filter(works).count();
        let mut room = AT_ONCE.saturating_sub(self.store.look(count));
        held.retain(|id| {
            let Ok(card) = self.card(id) else {
                return false;
            };
            if owed(&card) || self.errands.on(id) {
                return true;
            }
            if !untouched(&card) {
                self.store
                    .changed((id, false), |card| card.set(FIELD, Value::Null));
                return false;
            }
            if room == 0 {
                return true;
            }
            room -= usize::from(self.carried_on(&card));
            false
        });
    }

    fn carried_on(&self, card: &Card) -> bool {
        let id = card.id();
        let Some(by) = self.carrier(card) else {
            self.store.change(id, given_up);
            return false;
        };
        self.store.edit(id, |card| card.set(FIELD, Value::Null));
        self.runner.acting(id, &by);
        if unstarted(card) {
            self.start(id, (String::new(), true));
            return true;
        }
        let words = if unheard(card) { CARRY_ON } else { AFTER };
        self.speak(id, (words, Vec::new()), (card.text("effort"), None));
        true
    }
}

#[cfg(test)]
mod tests;

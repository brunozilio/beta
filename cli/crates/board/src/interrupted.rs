use crate::card::{Card, LEFT, spoken};
use crate::due::owed;
use crate::flow::Flow;
use crate::machine::now;
use crate::people::Person;
use crate::prompts::AFTER;
use crate::queue::{HELD, author, authored};
use crate::resuming::CARRY_ON;
use crate::runner::commanded;
use crate::showing::marked_note;
use crate::starting::unheard;
use crate::store::write_whole;
use crate::value::{holds, list, object, text};
use access::Role;
use json::Value;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

const ASKED: &str = "askedBy";
const PARKED: &str = "interrupted";
const PAUSE: Duration = Duration::from_millis(50);
const ABOUT: &str = "restart";
const RESTARTED: &str = "The server restarted";
const KEPT: &str = "restart.json";
const MINUTE: u64 = 60_000;
const WAITS: [u64; 3] = [0, MINUTE, 5 * MINUTE];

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
    let repeats = match text(item, "ask") {
        "question" => text(item, "drawing").is_empty(),
        "permission" => text(item, "status") == "expired",
        _ => false,
    };
    left && ((is(item, "ask") && !repeats) || is(item, "dialog"))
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

fn tried(items: &[Value]) -> usize {
    let turn = since(items, |item| told(item) || is(item, "result"));
    turn.iter().filter(|item| restart(item)).count()
}

fn exhausted() -> String {
    let times = WAITS.len();
    format!("The server stopped again after {times} tries to carry on; send a message to go on")
}

fn parked(card: &Card) -> bool {
    holds(card.0.get(PARKED)) && card.is("state", "idle") && !stopped(card)
}

fn goes_on(card: &Card) -> bool {
    let Some((cut, before)) = card.items().split_last() else {
        return false;
    };
    let left = card.is("state", "failed") && is(cut, "error") && text(cut, "text") == LEFT;
    let person = stopped(card) || put_away(card) || moved(card, cut);
    let waited = since(before, told).iter().any(asks) || commands(before);
    left && !person && !waited
}

fn marked(card: &mut Card) {
    let note = marked_note(ABOUT, RESTARTED);
    card.items_with(|items| {
        items.pop();
        items.push(note);
    });
}

fn given_up(card: &mut Card) {
    card.items_with(|items| items.pop());
    card.push(spoken("error", &exhausted()));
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

pub fn unasked(card: &Card) -> bool {
    asker(card).id == Person::server().id
}

impl Flow {
    pub(crate) fn asking_now(&self, card: &Card) -> Option<Person> {
        let given = asker(card);
        let acting = self.runner.person(card.id());
        if given.id == Person::server().id {
            return None;
        }
        let role = self.role_now((&given.id, given.role))?;
        let alone = match acting.id == given.id {
            true => acting.alone,
            false => role < Role::Admin,
        };
        Some(Person {
            role,
            alone,
            ..given
        })
    }

    pub(crate) fn resumes(&self) -> bool {
        let text = fs::read_to_string(self.data.join(KEPT)).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        kept.get("resume") != Some(&Value::Bool(false))
    }

    pub(crate) fn keep_resuming(&self, on: bool) -> Result<(), String> {
        let kept = object(vec![("resume", Value::Bool(on))]);
        write_whole(&self.data.join(KEPT), &kept.to_json())
    }

    pub(crate) fn interrupted(&self) -> Vec<String> {
        if !self.resumes() {
            return Vec::new();
        }
        let all = self.store.all().into_iter();
        let found = all.filter(|card| parked(card) || goes_on(card));
        found.map(|card| card.id().to_string()).collect()
    }

    pub(crate) fn carries_on(&self, cut: Vec<String>) {
        let flow = self.clone();
        thread::spawn(move || {
            for id in cut {
                while flow.card(&id).is_ok_and(|card| owed(&card)) || flow.errands.on(&id) {
                    thread::sleep(PAUSE);
                }
                if flow.runner.stopping.load(Ordering::SeqCst) {
                    return;
                }
                flow.carried_on(&id);
            }
        });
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

    fn carried_on(&self, id: &str) {
        let card = self.card(id).ok();
        let Some(card) = card.filter(|card| parked(card) || goes_on(card)) else {
            return;
        };
        let Some(wait) = WAITS.get(tried(card.items())) else {
            self.store.change(id, given_up);
            return;
        };
        let Some(by) = self.carrier(&card) else {
            return;
        };
        self.store.edit(id, |card| match parked(card) {
            true => card.set(PARKED, Value::Null),
            false => marked(card),
        });
        let _ = self.store.save();
        self.runner.acting(id, &by);
        let after = if *wait == 0 { 0 } else { now() + wait };
        if unstarted(&card) {
            return self.start_after(id, (String::new(), true), after);
        }
        let words = if unheard(&card) { CARRY_ON } else { AFTER };
        self.speak(id, (words, Vec::new()), (card.text("effort"), None), after);
    }
}

#[cfg(test)]
mod tests;

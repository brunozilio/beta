use crate::asks::{halted, pending};
use crate::board::Board;
use crate::card::Card;
use crate::dialogs::message;
use crate::fixing::{fix, unqueued};
use crate::flow::Flow;
use crate::images;
use crate::machine::now;
use crate::people::Person;
use crate::resuming::{back, sent_back, unplanned};
use crate::rework;
use crate::routes::{Call, Told, refuse};
use crate::runner::commanded;
use crate::starting::starts;
use crate::value::{figure, holds, list, object, set, string, text};
use access::Role;
use json::Value;
use std::sync::{Mutex, PoisonError};

pub const QUEUED: &str = "queued";
pub const HELD: &str = "queueHeld";
const MOST: usize = 20;

static SENDING: Mutex<()> = Mutex::new(());

pub struct Waiting {
    pub text: String,
    pub images: Vec<String>,
    pub effort: String,
    pub by: Person,
}

pub fn author(by: &Person) -> Value {
    object(vec![
        ("id", string(&by.id)),
        ("name", string(&by.name)),
        ("role", string(by.role.name())),
    ])
}

pub fn authored(entry: &Value) -> Person {
    let by = entry.get("by").unwrap_or(&Value::Null);
    Person {
        id: text(by, "id").to_string(),
        name: text(by, "name").to_string(),
        role: Role::named(text(by, "role")).unwrap_or(Role::Viewer),
        alone: false,
    }
}

fn entry(id: String, waiting: &Waiting) -> Value {
    object(vec![
        ("id", string(id)),
        ("text", string(&waiting.text)),
        ("images", images::named(&waiting.images)),
        ("effort", string(&waiting.effort)),
        ("by", author(&waiting.by)),
        ("at", figure(now())),
    ])
}

fn waiting(entry: &Value) -> Waiting {
    Waiting {
        text: text(entry, "text").to_string(),
        images: images::names(entry),
        effort: text(entry, "effort").to_string(),
        by: authored(entry),
    }
}

fn queue(card: &Card) -> Vec<Value> {
    list(&card.0, QUEUED).to_vec()
}

fn taken(card: &mut Card, item: &str) -> Option<Value> {
    let mut all = queue(card);
    let at = all.iter().position(|each| text(each, "id") == item)?;
    let found = all.remove(at);
    card.set(QUEUED, Value::Array(all));
    Some(found)
}

fn first(card: &mut Card) -> Option<Value> {
    let id = queue(card)
        .first()
        .map(|each| text(each, "id").to_string())?;
    taken(card, &id)
}

fn unasked(card: &mut Card) {
    if !card.is("state", "waiting") {
        return;
    }
    let waits = |item: &&mut Value| {
        let pending = text(item, "kind") == "ask" && text(item, "status") == "pending";
        pending && text(item, "ask") != "review"
    };
    card.items_with(|items| {
        let asks = items.iter_mut().filter(waits);
        asks.for_each(|ask| set(ask, "status", string("expired")));
    });
    card.say("state", "running");
}

fn room(card: &Card) -> Result<Vec<Value>, String> {
    let all = queue(card);
    if all.len() >= MOST {
        return Err(format!(
            "{MOST} messages are already queued; send one now or wait for the agent"
        ));
    }
    Ok(all)
}

fn add(card: &mut Card, made: Value) -> Result<(), String> {
    let mut all = room(card)?;
    all.push(made);
    card.set(QUEUED, Value::Array(all));
    Ok(())
}

fn ahead(card: &mut Card, made: Value) {
    unasked(card);
    let mut all = queue(card);
    all.insert(0, made);
    card.set(QUEUED, Value::Array(all));
    card.set(HELD, Value::Bool(false));
}

fn asks(card: &Card, alive: bool) -> bool {
    alive && card.is("state", "waiting") && halted(card)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Straight,
    Last,
    Answer,
    Behind,
}

fn place(card: &Card, alive: bool) -> Place {
    let left = !queue(card).is_empty() && !holds(card.0.get(HELD));
    match card.text("state") {
        "running" => Place::Last,
        _ if asks(card, alive) => Place::Answer,
        "idle" if left => Place::Behind,
        _ => Place::Straight,
    }
}

impl Flow {
    pub(crate) fn enqueue(&self, id: &str, said: &Waiting) -> Result<(), String> {
        let made = entry(self.random.uuid(), said);
        let added = self.store.change(id, |card| add(card, made));
        added.unwrap_or_else(|| Err("no such task".to_string()))
    }

    fn unheld(&self, id: &str, words: &str) {
        self.store.edit(id, |card| {
            card.set(HELD, Value::Bool(false));
            if fix(words) && sent_back(card) {
                back(card);
            } else if card.is("planState", "pending") && pending(card, None).is_none() {
                unplanned(card);
            }
        });
    }

    pub(crate) fn heard(&self, id: &str, (words, images): (&str, Vec<String>), effort: &str) {
        self.unheld(id, words);
        self.say(id, (words, images), effort);
    }

    pub(crate) fn unsaid(&self, id: &str, said: &Waiting) {
        self.unheld(id, &said.text);
        self.speak(id, (&said.text, Vec::new()), (&said.effort, None), 0);
    }

    pub(crate) fn drained(&self, id: &str) -> bool {
        let _held = SENDING.lock().unwrap_or_else(PoisonError::into_inner);
        self.goes_next(id)
    }

    fn goes_next(&self, id: &str) -> bool {
        let alive = self.runner.alive(id);
        let next = self.store.edit(id, |card| {
            let busy = card.is("state", "running") || starts(card) || asks(card, alive);
            let held = holds(card.0.get(HELD)) || busy;
            if held { None } else { first(card) }
        });
        let Some(next) = next.flatten() else {
            return false;
        };
        self.store.put(id);
        let next = waiting(&next);
        self.runner.acting(id, &next.by);
        self.heard(id, (&next.text, next.images), &next.effort);
        true
    }

    pub(crate) fn stopped(&self, id: &str) -> bool {
        if self.unqueued(id) {
            return true;
        }
        self.store
            .edit(id, |card| card.set(HELD, Value::Bool(true)));
        rework::stopped(&self.store, id);
        self.runner.interrupt(id)
    }

    fn interjected(&self, id: &str, words: &str) {
        match commanded(words) {
            true => rework::stopped(&self.store, id),
            false => rework::resumed(&self.store, id),
        }
        let line = message(vec![("type", string("interrupt"))]);
        if let Some(live) = self.runner.live().get(id) {
            live.write(line);
        }
    }

    fn placed(&self, id: &str, made: Value) -> Result<Place, String> {
        let alive = self.runner.alive(id);
        let placed = self.store.edit(id, |card| {
            let place = place(card, alive);
            match place {
                Place::Straight => Ok(()),
                Place::Answer => room(card).map(|_| ahead(card, made)),
                Place::Last | Place::Behind => add(card, made),
            }
            .map(|()| place)
        });
        let place = placed.unwrap_or_else(|| Err("no such task".to_string()))?;
        if place != Place::Straight {
            self.store.put(id);
        }
        Ok(place)
    }

    pub(crate) fn queues(&self, id: &str, said: Waiting) -> Result<(), String> {
        let _held = SENDING.lock().unwrap_or_else(PoisonError::into_inner);
        match self.placed(id, entry(self.random.uuid(), &said))? {
            Place::Straight => self.heard(id, (&said.text, said.images), &said.effort),
            Place::Answer => self.interjected(id, &said.text),
            Place::Behind => {
                self.goes_next(id);
            }
            Place::Last => {}
        }
        Ok(())
    }

    fn sent_now(&self, id: &str, item: &str) -> bool {
        let _held = SENDING.lock().unwrap_or_else(PoisonError::into_inner);
        let alive = self.runner.alive(id);
        let found = self.store.change(id, |card| {
            let found = taken(card, item)?;
            let running = card.is("state", "running") || asks(card, alive);
            if running {
                ahead(card, found.clone());
            }
            Some((found, running))
        });
        let Some((found, running)) = found.flatten() else {
            return false;
        };
        if running {
            self.interjected(id, text(&found, "text"));
            return true;
        }
        let found = waiting(&found);
        self.heard(id, (&found.text, found.images), &found.effort);
        true
    }
}

impl Board {
    pub(crate) fn queued_call(&self, call: &Call) -> Told {
        let item = text(&call.body, "item");
        if item.is_empty() || item.len() > 64 {
            return Err(refuse(400, "name the queued message"));
        }
        let gone = || refuse(404, "that message is no longer queued");
        if call.route.starts_with("POST ") {
            if !self.flow.sent_now(call.id, item) {
                return Err(gone());
            }
            return Ok(object(vec![("sent", Value::Bool(true))]));
        }
        let found = self.flow.store.change(call.id, |card| {
            let found = taken(card, item)?;
            unqueued(card, &found);
            Some(found)
        });
        let found = found.flatten().ok_or_else(gone)?;
        let shelf = (self.flow.data.as_path(), call.id);
        let pictures = images::sent(shelf, &images::names(&found))?;
        let mut removed = object(vec![("text", string(text(&found, "text")))]);
        set(&mut removed, "images", Value::Array(pictures));
        Ok(object(vec![("removed", removed)]))
    }
}

#[cfg(test)]
mod tests;

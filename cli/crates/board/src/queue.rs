use crate::asks::pending;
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
use crate::routes::{Call, Told, effort, refuse};
use crate::runner::commanded;
use crate::serving::modeled;
use crate::value::{figure, holds, list, object, said, set, string, text};
use access::Role;
use json::Value;

pub const QUEUED: &str = "queued";
pub const HELD: &str = "queueHeld";
const MOST: usize = 20;

pub struct Waiting {
    pub id: String,
    pub text: String,
    pub images: Vec<String>,
    pub effort: String,
    pub by: Person,
}

impl Waiting {
    pub fn of(words: &str, effort: &str, by: &Person) -> Waiting {
        Waiting {
            id: String::new(),
            text: words.to_string(),
            images: Vec::new(),
            effort: effort.to_string(),
            by: by.clone(),
        }
    }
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
        id: text(entry, "id").to_string(),
        text: text(entry, "text").to_string(),
        images: images::names(entry),
        effort: text(entry, "effort").to_string(),
        by: authored(entry),
    }
}

pub fn has(card: &Card, id: &str) -> bool {
    let mut all = card.items().iter().chain(list(&card.0, QUEUED));
    !id.is_empty() && all.any(|each| text(each, "id") == id)
}

pub fn named(body: &Value) -> Result<&str, String> {
    let id = text(body, "id");
    let plain = |each: u8| each.is_ascii_alphanumeric() || each == b'-';
    match id.len() <= 64 && id.bytes().all(plain) {
        true => Ok(id),
        false => Err("name the message with letters, digits and hyphens".to_string()),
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

impl Flow {
    pub(crate) fn enqueue(&self, id: &str, said: &Waiting) -> Result<(), String> {
        let made = match said.id.is_empty() {
            true => entry(self.random.uuid(), said),
            false => entry(said.id.clone(), said),
        };
        let added = self.store.change(id, |card| {
            let mut all = queue(card);
            if all.len() >= MOST {
                return false;
            }
            all.push(made);
            card.set(QUEUED, Value::Array(all));
            true
        });
        match added {
            Some(true) => Ok(()),
            Some(false) => Err(format!(
                "{MOST} messages are already queued; send one now or wait for the agent"
            )),
            None => Err("no such task".to_string()),
        }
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

    pub(crate) fn heard(&self, id: &str, said: Waiting) {
        self.unheld(id, &said.text);
        self.say(id, (&said.text, said.images), (&said.effort, &said.id));
    }

    pub(crate) fn unsaid(&self, id: &str, said: &Waiting) {
        self.unheld(id, &said.text);
        self.speak(id, (&said.text, Vec::new()), (&said.effort, None), 0);
    }

    pub(crate) fn drained(&self, id: &str) -> bool {
        let next = self.store.edit(id, |card| {
            let held = holds(card.0.get(HELD)) || card.is("state", "running");
            if held { None } else { first(card) }
        });
        let Some(next) = next.flatten() else {
            return false;
        };
        self.store.put(id);
        let next = waiting(&next);
        self.runner.acting(id, &next.by);
        self.heard(id, next);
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

    fn interjected(&self, id: &str) {
        let line = message(vec![("type", string("interrupt"))]);
        if let Some(live) = self.runner.live().get(id) {
            live.write(line);
        }
    }

    fn sent_now(&self, id: &str, item: &str) -> bool {
        let running = self.runner.running(id);
        let found = self.store.change(id, |card| {
            let found = taken(card, item)?;
            if running {
                let mut all = queue(card);
                all.insert(0, found.clone());
                card.set(QUEUED, Value::Array(all));
                card.set(HELD, Value::Bool(false));
            }
            Some(found)
        });
        let Some(found) = found.flatten() else {
            return false;
        };
        if running {
            match commanded(text(&found, "text")) {
                true => rework::stopped(&self.store, id),
                false => rework::resumed(&self.store, id),
            }
            self.interjected(id);
            return true;
        }
        self.heard(id, waiting(&found));
        true
    }
}

impl Board {
    pub(crate) fn messaged(&self, call: &Call, card: &Card) -> Told {
        let words = said(call.body.get("text")).trim().to_string();
        let images = images::read(&call.body).map_err(|why| refuse(400, &why))?;
        if words.is_empty() && images.is_empty() {
            return Err(refuse(400, "write a message first"));
        }
        let name = named(&call.body).map_err(|why| refuse(400, &why))?;
        if has(card, name) {
            return self.shown(call.id);
        }
        if self.redraws(call, card, &words) && images.is_empty() {
            return self.shown(call.id);
        }
        let effort = effort(&call.body).unwrap_or(card.text("effort"));
        let shelf = (self.flow.data.as_path(), call.id);
        let images = images::keep(shelf, self.flow.random.as_ref(), &images)?;
        modeled(card)?;
        let waiting = Waiting {
            id: name.to_string(),
            text: words,
            images,
            effort: effort.to_string(),
            by: call.person.clone(),
        };
        if self.flow.runner.running(call.id) {
            let queued = self.flow.enqueue(call.id, &waiting);
            queued.map_err(|why| refuse(400, &why))?;
            return self.shown(call.id);
        }
        self.flow.heard(call.id, waiting);
        self.shown(call.id)
    }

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

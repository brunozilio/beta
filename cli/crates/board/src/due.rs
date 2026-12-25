use crate::card::{Card, item_id};
use crate::concluding::{unclaimed, waited};
use crate::events::Folded;
use crate::flow::Flow;
use crate::owing::{UNDERSTOOD, owing, step};
use crate::remembering::Fact;
use crate::runner::{Ended, Heed};
use crate::showing::marked_note;
use crate::starting::starts;
use crate::tasks::trees_of;
use crate::threads::Reply;
use crate::value::{figure, holds, list, object, string, text, whole, within};
use json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const DUE: &str = "due";
const TURN: &str = "turn";
const DELIVERY: &str = "delivery";
const MERGING: &str = "merge";
pub const ASKED: &str = "asked";
const SETTLING: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(20);

#[derive(Default)]
pub struct Errands(Mutex<HashMap<String, usize>>);

pub struct Errand {
    all: Arc<Errands>,
    id: String,
}

impl Errands {
    fn held(&self) -> MutexGuard<'_, HashMap<String, usize>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(self: &Arc<Self>, id: &str) -> Errand {
        *self.held().entry(id.to_string()).or_default() += 1;
        Errand {
            all: Arc::clone(self),
            id: id.to_string(),
        }
    }

    pub fn on(&self, id: &str) -> bool {
        self.held().contains_key(id)
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        let mut held = self.all.held();
        if let Some(count) = held.get_mut(&self.id) {
            *count -= 1;
            if *count == 0 {
                held.remove(&self.id);
            }
        }
    }
}

pub fn due(card: &Card) -> Option<&Value> {
    card.0.get(DUE).filter(|due| **due != Value::Null)
}

pub fn turning(card: &Card) -> bool {
    due(card).is_some_and(|due| text(due, "kind") == TURN)
}

pub fn landing(card: &Card) -> bool {
    due(card).is_some_and(|due| text(due, "kind") == MERGING)
}

pub fn claim(card: &mut Card) -> Option<&mut Value> {
    within(&mut card.0, DUE).filter(|due| text(due, "kind") == MERGING)
}

pub fn delivering(card: &Card) -> bool {
    due(card).is_some_and(|due| [DELIVERY, MERGING].contains(&text(due, "kind")))
}

pub fn owed(card: &Card) -> bool {
    due(card).is_some() || (card.is("state", "idle") && starts(card))
}

fn marked(kind: &str, ended: Value) -> (String, Value) {
    let id = item_id();
    let fields = vec![
        ("id", string(&id)),
        ("kind", string(kind)),
        ("ended", ended),
    ];
    (id, object(fields))
}

fn kept(ended: &Ended) -> Value {
    let told = |text: &Option<String>| text.as_ref().map_or(Value::Null, string);
    let fact = |fact: &Fact| {
        let note = fact.note.map_or(Value::Null, figure);
        object(vec![("note", note), ("text", string(&fact.text))])
    };
    let facts = ended.folded.facts.iter().map(fact).collect();
    let reply = |(id, words): &Reply| object(vec![("id", string(id)), ("text", string(words))]);
    let replies = ended.folded.replies.iter().map(reply).collect();
    object(vec![
        ("ok", Value::Bool(ended.ok)),
        ("line", string(&ended.line)),
        ("result", told(&ended.folded.result)),
        ("plan", told(&ended.folded.plan)),
        ("planPath", told(&ended.folded.plan_path)),
        ("facts", Value::Array(facts)),
        ("replies", Value::Array(replies)),
        ("review", ended.folded.review.clone().unwrap_or(Value::Null)),
        ("made", ended.folded.made.clone().unwrap_or(Value::Null)),
    ])
}

fn read(kept: &Value) -> Ended {
    let told = |name: &str| kept.get(name).and_then(Value::as_str).map(str::to_string);
    let given = |name: &str| kept.get(name).filter(|given| **given != Value::Null);
    let fact = |fact: &Value| match fact {
        Value::String(words) => Fact::new(words),
        fact => Fact {
            note: whole(fact, "note").map(i64::unsigned_abs),
            text: text(fact, "text").to_string(),
        },
    };
    let facts = list(kept, "facts").iter().map(fact);
    let reply = |reply: &Value| {
        (
            text(reply, "id").to_string(),
            text(reply, "text").to_string(),
        )
    };
    let replies = list(kept, "replies").iter().map(reply);
    Ended {
        folded: Folded {
            result: told("result"),
            plan: told("plan"),
            plan_path: told("planPath"),
            facts: facts.collect(),
            review: given("review").cloned(),
            made: given("made").cloned(),
            replies: replies.collect(),
            ..Folded::default()
        },
        ok: holds(kept.get("ok")),
        line: text(kept, "line").to_string(),
    }
}

pub fn owe(card: &mut Card, ended: &Ended) {
    card.set(DUE, marked(TURN, kept(ended)).1);
}

pub fn dropped(card: &mut Card) {
    if due(card).is_some() {
        card.set(DUE, Value::Null);
    }
}

fn reserved(card: &mut Card, kind: &str) -> Option<String> {
    if owed(card) {
        return None;
    }
    let (id, due) = marked(kind, Value::Null);
    card.set(DUE, due);
    Some(id)
}

pub fn claimed(card: &mut Card) -> Option<String> {
    reserved(card, DELIVERY)
}

pub fn merging(card: &mut Card) -> Option<String> {
    reserved(card, MERGING)
}

fn unmeasured(card: &Card) -> bool {
    let none = |name| whole(&card.0, name).unwrap_or(0) == 0;
    let bare = card.0.get("pull").is_none_or(|pull| *pull == Value::Null);
    let rests = card.is("state", "idle") && card.is("column", "working");
    rests && card.is("planState", "accepted") && bare && none("added") && none("removed")
}

pub fn summary(card: &Card) -> String {
    let mut results = card.items().iter().rev();
    let last = results.find(|item| text(item, "kind") == "result");
    last.map_or("", |item| text(item, "text")).to_string()
}

impl Flow {
    pub(crate) fn background(
        &self,
        id: &str,
        work: impl FnOnce(&Flow, &str) -> Result<(), String> + Send + 'static,
    ) {
        let errand = self.errands.begin(id);
        let (flow, id) = (self.clone(), id.to_string());
        thread::spawn(move || {
            if let Err(why) = work(&flow, &id) {
                flow.fail(&id, &why);
            }
            drop(errand);
        });
    }

    pub(crate) fn paid(&self, id: &str, which: &str) {
        self.store.change(id, |card| {
            if due(card).is_some_and(|due| text(due, "id") == which) {
                dropped(card);
            }
        });
        self.admits();
    }

    pub(crate) fn followed_up(&self, id: &str, ended: &Ended) {
        let _errand = self.errands.begin(id);
        let which = self.store.edit(id, |card| {
            due(card).map_or(String::new(), |due| text(due, "id").to_string())
        });
        self.turned(id, ended);
        self.paid(id, &which.unwrap_or_default());
        self.cleared(id);
        self.read_due(id);
    }

    fn recovered(&self, card: &Card) {
        let (id, Some(due)) = (card.id(), due(card)) else {
            return;
        };
        if text(due, "kind") == MERGING {
            return self.lands_again(id, due);
        }
        let ended = read(due.get("ended").unwrap_or(&Value::Null));
        match (text(due, "kind"), card.text("state")) {
            (TURN, "failed") => {
                self.mapped(id, &ended);
                self.shelved(id, &ended);
                let _ = self.delivery.measure(self, id);
            }
            (TURN, _) => self.turned(id, &ended),
            (DELIVERY, "idle") => {
                if let Err(why) = self.opens_pulls(id) {
                    let told = marked_note("fail", &why);
                    self.store.change(id, |card| card.push(told));
                }
            }
            _ => {}
        }
        self.paid(id, text(due, "id"));
    }

    pub(crate) fn recover(&self) {
        self.drops_old_marks();
        let all = self.store.all();
        for card in all
            .iter()
            .filter(|card| due(card).is_some() || owing(card) || unclaimed(card))
        {
            let (flow, errand) = (self.clone(), self.errands.begin(card.id()));
            let card = card.clone();
            thread::spawn(move || {
                flow.recovered(&card);
                flow.caught_up(card.id());
                if let Some(owed) = step(&card, UNDERSTOOD) {
                    flow.agreed(card.id(), text(&owed, "id"));
                }
                drop(errand);
            });
        }
        self.confirms_cut(&all);
        let rests = |card: &Card| due(card).is_none() && unmeasured(card);
        let caught: Vec<Card> = all.into_iter().filter(rests).collect();
        let flow = self.clone();
        thread::spawn(move || {
            for card in caught.iter().filter(|card| !trees_of(card).is_empty()) {
                let _ = flow.delivery.measure(&flow, card.id());
            }
            for card in flow.store.all().iter().filter(|card| waited(card)) {
                flow.awaits_review(card.id());
            }
        });
    }

    pub(crate) fn settled(&self) {
        let start = Instant::now();
        let busy = |card: &Card| owed(card) || self.errands.on(card.id());
        while self.store.look(|cards| cards.iter().any(busy)) && start.elapsed() < SETTLING {
            thread::sleep(PAUSE);
        }
    }
}

#[cfg(test)]
mod tests;

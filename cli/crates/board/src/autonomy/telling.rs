use super::sending::MARK;
use super::{FAIL, MERGES, PULL, named, noted, own};
use crate::acts::MERGE;
use crate::audit::recorded;
use crate::card::{Card, item_id};
use crate::due::{ASKED, claim, landing};
use crate::flow::Flow;
use crate::merging::{Merged, Open};
use crate::risk;
use crate::routes::Refused;
use crate::tasks::{home_of, trees_of};
use crate::trouble::target;
use crate::value::{object, said, set, string, text};
use json::Value;
use std::sync::{Mutex, PoisonError};
use std::thread;

const TAKEN: &str = "taken";

static CONFIRMING: Mutex<()> = Mutex::new(());

struct Told<'a> {
    number: &'a str,
    url: &'a str,
    name: String,
}

pub(super) fn name(each: &Open) -> String {
    named(each.place(), each.seen())
}

fn pending(item: &Value) -> bool {
    item.get(TAKEN).is_some_and(|taken| *taken != Value::Null)
}

fn taken<'a>(card: &'a Card, name: &str) -> Option<&'a Value> {
    let ours = |item: &&Value| pending(item) && own(item, MERGES, name);
    card.items().iter().rfind(ours)?.get(TAKEN)
}

fn settled(card: &mut Card, name: &str) {
    if taken(card, name).is_some() {
        card.items_with(|items| {
            let ours = |item: &&mut Value| pending(item) && own(item, MERGES, name);
            items
                .iter_mut()
                .filter(ours)
                .for_each(|item| set(item, TAKEN, Value::Null));
        });
    }
}

fn answered(card: &mut Card, (name, note): (&str, Value)) {
    let ours = |due: &&mut Value| {
        let asked = due.get(ASKED);
        asked.is_some_and(|asked| text(asked, "pull") == name)
    };
    if let Some(due) = claim(card).filter(ours) {
        set(due, ASKED, Value::Null);
    }
    settled(card, name);
    card.push(note);
}

fn unconfirmed(card: &Card) -> bool {
    card.items().iter().any(pending)
}

impl Flow {
    pub(super) fn answers(
        &self,
        id: &str,
        (each, method): (&Open, &str),
        merged: Result<Merged, Refused>,
    ) -> bool {
        match merged {
            Ok(Merged::Here) => self.tells_merged(id, each, method),
            Ok(Merged::Found) => self.tells_found(id, each),
            Ok(Merged::Taken) => self.tells_taken(id, each, method),
            Ok(Merged::Other) => self.delivery.following.soon(id),
            Err(Refused(_, ref why)) => self.tells_failed(id, &name(each), why),
        }
        matches!(merged, Ok(Merged::Here | Merged::Found))
    }

    pub(crate) fn assumed(&self, id: &str, each: &Open) {
        self.store.change(id, |card| settled(card, &name(each)));
    }

    pub(super) fn tells_failed(&self, id: &str, name: &str, why: &str) {
        let words = format!("The merge waits for you, it failed on its own: {why}");
        let note = noted((FAIL, &words), MERGES, &[name.to_string()]);
        self.store.change(id, |card| answered(card, (name, note)));
    }

    pub(super) fn tells_found(&self, id: &str, each: &Open) {
        let (_, number) = each.place();
        let words = format!(
            "Pull request #{number} is already merged; the server's own try was not confirmed"
        );
        self.tells_pull(id, (&name(each), &words), Value::Null);
    }

    pub(super) fn tells_taken(&self, id: &str, each: &Open, method: &str) {
        let (_, number) = each.place();
        let words =
            format!("GitHub took pull request #{number} to merge, but did not confirm it yet");
        let line = self.line(id);
        let taken = vec![("method", string(method)), ("risk", string(line))];
        self.tells_pull(id, (&name(each), &words), object(taken));
    }

    pub(super) fn asks(
        &self,
        id: &str,
        (name, number): (&str, &str),
        method: &str,
    ) -> Result<(), String> {
        self.makes_room_for_marks()?;
        let asked = object(vec![
            (MARK, string(item_id())),
            ("pull", string(name)),
            ("number", string(number)),
            ("method", string(method)),
            ("risk", string(self.line(id))),
        ]);
        self.store.change(id, |card| {
            if let Some(due) = claim(card) {
                set(due, ASKED, asked);
            }
        });
        self.store.save()
    }

    pub(crate) fn tells_cut(&self, id: &str, asked: &Value) {
        let number = text(asked, "number");
        let words = format!(
            "The server restarted while it merged pull request #{number}; GitHub did not confirm it yet"
        );
        self.tells_pull(id, (text(asked, "pull"), &words), asked.clone());
    }

    pub(super) fn tells_merged(&self, id: &str, each: &Open, method: &str) {
        let told = Told {
            number: each.place().1,
            url: text(each.seen(), "url"),
            name: name(each),
        };
        self.records(id, &told, (method, &self.line(id)));
    }

    pub(crate) fn confirms_cut(&self, all: &[Card]) {
        for card in all.iter().filter(|card| unconfirmed(card)) {
            let (flow, id) = (self.clone(), card.id().to_string());
            let errand = self.errands.begin(&id);
            thread::spawn(move || {
                flow.confirms(&id);
                drop(errand);
            });
        }
    }

    pub(crate) fn confirms(&self, id: &str) {
        let _one = CONFIRMING.lock().unwrap_or_else(PoisonError::into_inner);
        let card = self.store.get(id);
        let Some(card) = card.filter(unconfirmed) else {
            return;
        };
        for tree in trees_of(&card) {
            let merged = |pull: &&Value| {
                text(pull, "state") == "MERGED" && text(pull, "base") == target(&tree)
            };
            let Some(pull) = tree.get("pull").filter(merged) else {
                continue;
            };
            let number = said(pull.get("number"));
            let told = Told {
                number: &number,
                url: text(pull, "url"),
                name: named((&home_of(&tree), &number), pull),
            };
            let now = self.store.get(id).filter(|card| !landing(card));
            if let Some(taken) = now.as_ref().and_then(|card| taken(card, &told.name)) {
                self.records(id, &told, (text(taken, "method"), text(taken, "risk")));
            }
        }
    }

    fn line(&self, id: &str) -> String {
        let card = self.store.get(id);
        card.map_or(String::new(), |card| risk::told(&card).to_string())
    }

    fn records(&self, id: &str, told: &Told, (method, line): (&str, &str)) {
        let fields = [("method", method), ("pull", told.url), ("risk", line)];
        if !recorded(&self.delivery.home, MERGE, (id, told.url)) {
            self.did(id, MERGE, &fields);
        }
        let number = told.number;
        let words =
            format!("Pull request #{number} merged without a review, the risk is low: {line}");
        self.tells_pull(id, (&told.name, &words), Value::Null);
    }

    fn tells_pull(&self, id: &str, (name, words): (&str, &str), taken: Value) {
        let mut note = noted((PULL, words), MERGES, &[name.to_string()]);
        set(&mut note, TAKEN, taken);
        self.store.change(id, |card| answered(card, (name, note)));
        self.delivery.following.soon(id);
    }
}

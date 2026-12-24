use super::{FAIL, MERGES, PULL, named, noted, own};
use crate::acts::MERGE;
use crate::card::Card;
use crate::due::{asking, landing};
use crate::flow::Flow;
use crate::merging::Open;
use crate::risk;
use crate::tasks::{home_of, trees_of};
use crate::trouble::target;
use crate::value::{object, said, set, string, text};
use json::Value;

const TAKEN: &str = "taken";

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

fn settled(card: &mut Card, ours: impl Fn(&Value) -> bool) -> Option<Value> {
    if !card.items().iter().any(|item| pending(item) && ours(item)) {
        return None;
    }
    card.items_with(|items| {
        let mut taken = None;
        for item in items.iter_mut().filter(|item| pending(item) && ours(item)) {
            taken = item.get(TAKEN).cloned();
            set(item, TAKEN, Value::Null);
        }
        taken
    })
}

impl Flow {
    pub(crate) fn assumed(&self, id: &str, each: &Open) {
        let name = name(each);
        self.store
            .change(id, |card| settled(card, |item| own(item, MERGES, &name)));
    }

    pub(super) fn tells_failed(&self, id: &str, each: &Open, why: &str) {
        let words = format!("The merge waits for you, it failed on its own: {why}");
        let note = noted((FAIL, &words), MERGES, &[name(each)]);
        self.store.change(id, |card| card.push(note));
    }

    pub(super) fn tells_found(&self, id: &str, each: &Open) {
        let (_, number) = each.place();
        let words = format!(
            "Pull request #{number} is already merged; the server's own try was not confirmed"
        );
        self.tells_pull(id, noted((PULL, &words), MERGES, &[name(each)]));
    }

    pub(super) fn tells_taken(&self, id: &str, each: &Open, method: &str) {
        let (_, number) = each.place();
        let words =
            format!("GitHub took pull request #{number} to merge, but did not confirm it yet");
        let mut note = noted((PULL, &words), MERGES, &[name(each)]);
        let line = self.line(id);
        let taken = vec![("method", string(method)), ("risk", string(line))];
        set(&mut note, TAKEN, object(taken));
        self.tells_pull(id, note);
    }

    pub(super) fn asks(&self, id: &str, each: &Open, method: &str) {
        let asked = object(vec![
            ("pull", string(name(each))),
            ("number", string(each.place().1)),
            ("method", string(method)),
            ("risk", string(self.line(id))),
        ]);
        self.store.change(id, |card| asking(card, asked));
        self.store.save();
    }

    pub(super) fn asked_no_more(&self, id: &str) {
        self.store.change(id, |card| asking(card, Value::Null));
    }

    pub(crate) fn tells_cut(&self, id: &str, asked: &Value) {
        let number = text(asked, "number");
        let words = format!(
            "The server restarted while it merged pull request #{number}; GitHub did not confirm it yet"
        );
        let pull = text(asked, "pull").to_string();
        let mut note = noted((PULL, &words), MERGES, &[pull]);
        set(&mut note, TAKEN, asked.clone());
        self.tells_pull(id, note);
    }

    pub(super) fn tells_merged(&self, id: &str, each: &Open, method: &str) {
        let told = Told {
            number: each.place().1,
            url: text(each.seen(), "url"),
            name: name(each),
        };
        self.assumed(id, each);
        self.records(id, &told, (method, &self.line(id)));
    }

    pub(crate) fn confirms(&self, id: &str) {
        let card = self.store.get(id);
        let Some(card) = card.filter(|card| card.items().iter().any(pending)) else {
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
            let taken = self.store.change(id, |card| match landing(card) {
                true => None,
                false => settled(card, |item| own(item, MERGES, &told.name)),
            });
            if let Some(taken) = taken.flatten() {
                self.records(id, &told, (text(&taken, "method"), text(&taken, "risk")));
            }
        }
    }

    fn line(&self, id: &str) -> String {
        let card = self.store.get(id);
        card.map_or(String::new(), |card| risk::told(&card).to_string())
    }

    fn records(&self, id: &str, told: &Told, (method, line): (&str, &str)) {
        let fields = [("method", method), ("pull", told.url), ("risk", line)];
        self.did(id, MERGE, &fields);
        let number = told.number;
        let words =
            format!("Pull request #{number} merged without a review, the risk is low: {line}");
        let name = told.name.clone();
        self.tells_pull(id, noted((PULL, &words), MERGES, &[name]));
    }

    fn tells_pull(&self, id: &str, note: Value) {
        self.store.change(id, |card| card.push(note));
        self.delivery.following.soon(id);
    }
}

use super::keeping::{belongs, kept};
use super::{FILE, PICKED, Picked, answers, aside, asking, latest, numbered, on, pick, unasked};
use crate::asks::pending;
use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::people::Person;
use crate::queue::named;
use crate::resuming::building;
use crate::review::{ONLY_OPERATORS, who};
use crate::routes::{Call, Told, refuse};
use crate::value::{holds, object, set, string, text, whole};
use crate::web::asked;
use access::Role;
use json::Value;

const GONE: &str = "that drawing was already replaced or its plan is being built";

fn in_front(card: &Card, item: &Value) -> bool {
    let waits = |ask: &&Value| {
        text(ask, "kind") == "ask"
            && text(ask, "status") == "pending"
            && text(ask, "ask") != "review"
    };
    let front = card.items().iter().rev().find(waits);
    front.is_some_and(|ask| text(ask, FILE) == text(item, "id"))
}

impl Flow {
    pub(crate) fn picked(&self, card: &Card, (asked, ask): (i64, &Value)) -> bool {
        if !holds(ask.get(PICKED)) {
            return false;
        }
        let body = object(vec![("answers", answers(card, ask, ""))]);
        let done = self.answer(&Person::server(), card.id(), asked, &body);
        let waits = |card: Card| pending(&card, Some(asked)).is_some();
        done.is_ok() || !self.card(card.id()).is_ok_and(waits)
    }
}

impl Board {
    pub(crate) fn drawing_call(&self, call: &Call, card: &Card) -> Told {
        if call.route.starts_with("GET ") {
            let name = asked(call.query, "name").filter(|name| belongs(card, name));
            let found = name.and_then(|name| kept((&self.flow.data, call.id), &name));
            let found = found.ok_or_else(|| refuse(404, "no such drawing"))?;
            return Ok(found.value());
        }
        let gone = || refuse(409, GONE);
        let item = latest(card).ok_or_else(gone)?;
        if text(item, "id") != text(&call.body, "item") || building(card) {
            return Err(gone());
        }
        let ask = asking(card, item);
        if ask.is_none() && !call.person.is_at_least(Role::Operator) {
            return Err(refuse(403, ONLY_OPERATORS));
        }
        let (at, option) = (
            numbered(&call.body, "decision"),
            numbered(&call.body, "option"),
        );
        let given = at.zip(option);
        let given = given.ok_or_else(|| refuse(400, "name the decision and the option"))?;
        let id = text(item, "id").to_string();
        let picked = self.flow.store.change(call.id, |card| {
            let picked = on(card, &id, |item| pick(item, given));
            let mut items = card.items().iter();
            let item = items.find(|item| text(item, "id") == id);
            let early = item.is_some_and(|item| unasked(card.items(), item));
            picked.map_or_else(|| Err(GONE.to_string()), |each| Ok((each?, early)))
        });
        let (picked, early) = picked.ok_or_else(gone)?.map_err(|why| refuse(400, &why))?;
        if !picked.complete || !picked.changed || early {
            return self.after(call, Ok(()));
        }
        let now = self.flow.card(call.id)?;
        match asking(&now, item) {
            Some(_) if self.flow.runner.alive(call.id) => self.replies(call, (&now, item), ""),
            Some(ask) => {
                let ask = text(ask, "id").to_string();
                self.flow
                    .store
                    .edit(call.id, |card| card.mark(&ask, "answered", None));
                self.repicked(call, &now, &picked)
            }
            None => self.repicked(call, &now, &picked),
        }
    }

    fn replies(&self, call: &Call, (card, item): (&Card, &Value), words: &str) -> Told {
        let Some(ask) = asking(card, item) else {
            return Err(refuse(409, GONE));
        };
        let number = whole(ask, "asked").unwrap_or_default();
        let body = object(vec![("answers", answers(card, ask, words))]);
        let done = self.flow.answer(call.person, call.id, number, &body);
        self.after(call, done)
    }

    fn repicked(&self, call: &Call, card: &Card, picked: &Picked) -> Told {
        let plans = card.is("planState", "pending") && !card.is("state", "running");
        let field = if plans { "feedback" } else { "text" };
        let body = object(vec![
            ("choice", string("keep")),
            (field, string(&picked.said)),
        ]);
        let said = Call { body, ..*call };
        match plans {
            true => self.planned_call(&said),
            false => self.messaged(&said, card),
        }
    }

    pub(crate) fn redraws(&self, call: &Call, card: &Card, words: &str) -> bool {
        let Some(item) = latest(card).filter(|_| !words.is_empty()) else {
            return false;
        };
        if !in_front(card, item) {
            return false;
        }
        if self.replies(call, (card, item), words).is_err() {
            let id = text(item, "id");
            self.flow.store.change(call.id, |card| {
                if asking(card, item).is_none() {
                    on(card, id, aside);
                }
            });
            return false;
        }
        let mut said = crate::card::spoken("user", words);
        if let Some(by) = who(call.person).filter(|_| *call.person != Person::server()) {
            set(&mut said, "by", by);
        }
        if let Ok(name) = named(&call.body)
            && !name.is_empty()
        {
            set(&mut said, "id", string(name));
        }
        self.flow.store.change(call.id, |card| card.push(said));
        true
    }
}

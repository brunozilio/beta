use super::keeping::{belongs, kept};
use super::sealing::{carried, given, leaving};
use super::{FILE, PICKED, Picked, aside, asking, latest, numbered, on, pick, unasked};
use crate::asks::{pending, reserve};
use crate::board::Board;
use crate::card::Card;
use crate::flow::Flow;
use crate::handing::settled;
use crate::people::Person;
use crate::queue::named;
use crate::resuming::building;
use crate::review::{self, ONLY_OPERATORS, who};
use crate::routes::{Call, Told, refuse};
use crate::value::{holds, object, set, string, text, whole};
use crate::web::asked;
use access::Role;
use json::Value;
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(5);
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

type Chosen = Option<(Picked, Option<Value>)>;

fn chose(card: &mut Card, item: &Value, chosen: (usize, usize)) -> Result<Chosen, String> {
    let id = text(item, "id");
    let picked = on(card, id, |item| pick(item, chosen)).ok_or(GONE)??;
    if !picked.complete {
        return Ok(None);
    }
    let ask = asking(card, item);
    if !picked.changed {
        let ask = ask.or_else(|| leaving(card, item)).cloned();
        return Ok(ask.map(|ask| (picked, Some(ask))));
    }
    let early = ask.is_none() && picked.runs && unasked(card.items(), id);
    Ok((!early).then(|| (picked, ask.cloned())))
}

impl Flow {
    pub(crate) fn picked(&self, card: &Card, (asked, ask): (i64, &Value)) -> bool {
        if !holds(ask.get(PICKED)) {
            return false;
        }
        let done = self.picks_sent(&Person::server(), card.id(), (asked, ""));
        let waits = |card: Card| pending(&card, Some(asked)).is_some();
        done.is_ok() || !self.card(card.id()).is_ok_and(waits)
    }

    pub(crate) fn confirmed(&self, id: &str, ask: &Value, chosen: (usize, usize)) -> bool {
        let until = Instant::now() + PATIENCE;
        loop {
            let told = self.card(id).map(|card| carried(&card, ask, chosen));
            match told {
                Ok(Some(told)) => return told,
                Ok(None) if Instant::now() < until => thread::sleep(PAUSE),
                _ => return false,
            }
        }
    }

    fn picks_sent(&self, by: &Person, id: &str, (asked, words): (i64, &str)) -> Result<(), String> {
        let card = self.card(id)?;
        let ask = pending(&card, Some(asked)).ok_or(review::GONE)?;
        self.settle(by, id, (ask, given(&card, ask, words)?))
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
        let tells = call.person.is_at_least(Role::Operator);
        let barred = || refuse(403, ONLY_OPERATORS);
        if !tells && asking(card, item).is_none() {
            return Err(barred());
        }
        let (at, option) = (
            numbered(&call.body, "decision"),
            numbered(&call.body, "option"),
        );
        let chosen = at.zip(option);
        let chosen = chosen.ok_or_else(|| refuse(400, "name the decision and the option"))?;
        let kept = self.flow.store.change(call.id, |card| {
            match tells || asking(card, item).is_some() {
                true => chose(card, item, chosen).map_err(|why| refuse(400, &why)),
                false => Err(barred()),
            }
        });
        let Some((picked, ask)) = kept.ok_or_else(gone)?? else {
            return self.after(call, Ok(()));
        };
        let now = self.flow.card(call.id)?;
        if let Some(ask) = &ask {
            if !picked.changed || self.flow.runner.alive(call.id) {
                let done = self.replies(call, ask, "").or_else(|why| {
                    let told = self.flow.confirmed(call.id, ask, chosen);
                    told.then_some(()).ok_or(why)
                });
                return self.after(call, done);
            }
            let held = self.flow.store.edit(call.id, |card| {
                let own = text(ask, "id");
                let held = reserve(card, own);
                if held {
                    card.sign(own, settled(call.person));
                }
                held
            });
            if held != Some(true) && !tells {
                return Err(barred());
            }
        }
        self.repicked(call, &now, &picked)
    }

    fn replies(&self, call: &Call, ask: &Value, words: &str) -> Result<(), String> {
        let number = whole(ask, "asked").unwrap_or_default();
        self.flow.picks_sent(call.person, call.id, (number, words))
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
        let told = asking(card, item).map(|ask| self.replies(call, ask, words));
        if !told.is_some_and(|told| told.is_ok()) {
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

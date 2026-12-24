use super::keeping::{belongs, kept};
use super::sealing::{carried, given, in_front, leaving, noted, reopened};
use super::{PICKED, Picked, aside, asking, latest, numbered, on, pick, unasked, unpick};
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
const REPLACED: &str = "the agent was answered with another option for that decision";

fn takes<'a>(card: &'a Card, id: &str) -> Option<&'a Value> {
    latest(card).filter(|item| text(item, "id") == id && !building(card))
}

type Chosen = Option<(Picked, Option<Value>)>;

fn chose(card: &mut Card, item: &Value, chosen: (usize, usize)) -> Result<Chosen, String> {
    let id = text(item, "id");
    let picked = on(card, id, |item| pick(item, chosen)).ok_or(GONE)??;
    let ask = asking(card, item).filter(|_| picked.complete);
    if !picked.changed {
        let ask = ask.or_else(|| leaving(card, item)).cloned();
        return Ok(ask.map(|ask| (picked, Some(ask))));
    }
    if !picked.complete {
        return Ok(None);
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
        if done.is_err() {
            self.store.change(card.id(), |card| reopened(card, ask));
        }
        let waits = |card: Card| pending(&card, Some(asked)).is_some();
        done.is_ok() || !self.card(card.id()).is_ok_and(waits)
    }

    pub(crate) fn confirmed(&self, id: &str, ask: &Value, chosen: (usize, usize)) -> bool {
        let until = Instant::now() + PATIENCE;
        loop {
            let told = self.store.look(|cards| {
                let card = cards.iter().find(|card| card.id() == id)?;
                Some(carried(card, ask, chosen))
            });
            match told {
                Some(Some(told)) => return told,
                Some(None) if Instant::now() < until => thread::sleep(PAUSE),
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
        let runner = &self.flow.runner;
        runner
            .picking
            .alone(call.id, || self.picked_call(call, card))
    }

    fn picked_call(&self, call: &Call, card: &Card) -> Told {
        let gone = || refuse(409, GONE);
        let item = takes(card, text(&call.body, "item")).ok_or_else(gone)?;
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
            takes(card, text(item, "id")).ok_or_else(gone)?;
            match tells || asking(card, item).is_some() {
                true => chose(card, item, chosen).map_err(|why| refuse(400, &why)),
                false => Err(barred()),
            }
        });
        let Some((picked, ask)) = kept.ok_or_else(gone)?? else {
            return self.after(call, Ok(()));
        };
        let told = self.delivers(call, ask.as_ref(), (chosen, &picked));
        if told.is_err() {
            let before = picked.before.filter(|_| picked.changed);
            self.flow.store.change(call.id, |card| {
                let lost = |ask: &Value| carried(card, ask, chosen) == Some(false);
                if ask.as_ref().is_none_or(lost) {
                    on(card, text(item, "id"), |item| unpick(item, chosen, before));
                }
            });
        }
        told
    }

    fn delivers(
        &self,
        call: &Call,
        ask: Option<&Value>,
        (chosen, picked): ((usize, usize), &Picked),
    ) -> Told {
        let now = self.flow.card(call.id)?;
        if let Some(ask) = ask {
            if self.flow.runner.alive(call.id) {
                return self.sends(call, ask, chosen);
            }
            if let Some(told) = self.wakes(call, (&now, ask), chosen) {
                return told;
            }
            if !picked.changed || self.flow.confirmed(call.id, ask, chosen) {
                return self.sends(call, ask, chosen);
            }
            if !call.person.is_at_least(Role::Operator) {
                return Err(refuse(403, ONLY_OPERATORS));
            }
        }
        self.repicked(call, &now, &picked.said)
    }

    pub(crate) fn sends(&self, call: &Call, ask: &Value, chosen: (usize, usize)) -> Told {
        let done = self.replies(call, ask, "");
        if self.flow.confirmed(call.id, ask, chosen) {
            return self.after(call, Ok(()));
        }
        done?;
        Err(refuse(409, REPLACED))
    }

    pub(crate) fn wakes(
        &self,
        call: &Call,
        (now, ask): (&Card, &Value),
        chosen: (usize, usize),
    ) -> Option<Told> {
        let own = text(ask, "id");
        let held = self.flow.store.edit(call.id, |card| {
            reserve(card, own).then(|| noted(card, ask).unwrap_or_default())
        });
        let told = self.repicked(call, now, &held.flatten()?);
        self.flow.store.change(call.id, |card| match told.is_ok() {
            true => card.sign(own, settled(call.person)),
            false => {
                card.mark(own, "pending", None);
            }
        });
        let carried = told.is_err() || self.flow.confirmed(call.id, ask, chosen);
        Some(if carried {
            told
        } else {
            Err(refuse(409, REPLACED))
        })
    }

    fn replies(&self, call: &Call, ask: &Value, words: &str) -> Result<(), String> {
        let number = whole(ask, "asked").unwrap_or_default();
        self.flow.picks_sent(call.person, call.id, (number, words))
    }

    fn repicked(&self, call: &Call, card: &Card, said: &str) -> Told {
        let plans = card.is("planState", "pending") && !card.is("state", "running");
        let field = if plans { "feedback" } else { "text" };
        let body = object(vec![("choice", string("keep")), (field, string(said))]);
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
        if !in_front(card, text(item, "id")) {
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

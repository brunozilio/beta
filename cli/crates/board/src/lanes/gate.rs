use super::{
    BUILD, FIELD, Held, LANES, Load, PAUSED, Standing, ahead, answering, left, load, next, placed,
    placed_at, queued, since, stands, wait, waiting_in, waits,
};
use crate::begins::{Kind, Work};
use crate::card::Card;
use crate::crew::{Place, busy, picked};
use crate::due::delivering;
use crate::flow::Flow;
use crate::machine::now;
use crate::people::Person;
use crate::queue::authored;
use crate::rework;
use crate::starting;
use crate::value::{figure, object, set, string, within};
use json::Value;

impl Flow {
    fn loads(&self, but: &str) -> [Load; 3] {
        self.store
            .look(|cards| LANES.map(|lane| load(cards, lane, but)))
    }

    fn departed(&self) {
        let leaving = |card: &&Card| rework::awaits(card);
        let named = |card: &Card| card.id().to_string();
        let find = |cards: &[Card]| cards.iter().filter(leaving).map(named).collect();
        let all: Vec<String> = self.store.look(find);
        for id in all {
            self.store.changed((&id, false), rework::left_waiting);
        }
    }

    fn arranged(&self, held: &mut Held) {
        self.departed();
        for lane in LANES {
            let mut all: Vec<(i64, String, Standing)> = self.store.look(|cards| {
                let own = cards.iter().filter(|card| waiting_in(card, lane));
                let at = |card: &Card| since(card).unwrap_or(0);
                own.map(|card| (at(card), card.id().to_string(), stands(card)))
                    .collect()
            });
            all.sort_by(|one, two| (one.0, &one.1).cmp(&(two.0, &two.1)));
            for (place, (_, id, before)) in (1..).zip(all) {
                let standing = Standing {
                    place,
                    full: held.full,
                    paused: held.pausing(lane),
                };
                if standing != before {
                    self.store
                        .changed((&id, false), |card| placed_at(card, standing));
                }
            }
        }
        let now = self.lanes_now(held);
        if now != held.told {
            self.store.tell(object(vec![("lanes", now.clone())]));
            held.told = now;
        }
    }

    fn lanes_now(&self, held: &Held) -> Value {
        let loads = LANES.into_iter().zip(self.loads(""));
        let each = |(lane, load): (&'static str, Load)| {
            let told = vec![
                ("limit", held.limits.value(lane)),
                ("busy", figure(load.working as u64)),
                (PAUSED, Value::Bool(held.limits.paused(lane))),
            ];
            (lane, object(told))
        };
        let mut told: Vec<(&str, Value)> = loads.map(each).collect();
        let by = if held.paused { "update" } else { "" };
        told.push((PAUSED, string(by)));
        told.push(("workers", self.crew_told(held.limits.central())));
        object(told)
    }

    pub(crate) fn lanes_told(&self) -> Value {
        self.lanes_now(&self.lanes.held())
    }

    pub(crate) fn begins(&self, id: &str, kind: Kind, make: impl FnOnce(&mut Card) -> Work) {
        self.begins_if(id, kind, (|_: &mut Card| true, make));
    }

    pub(crate) fn begins_if(
        &self,
        id: &str,
        kind: Kind,
        (may, make): (
            impl FnOnce(&mut Card) -> bool,
            impl FnOnce(&mut Card) -> Work,
        ),
    ) {
        let places = self.places();
        let mut held = self.lanes.held();
        held.full = self.tidy.short(held.full);
        let last = self
            .store
            .look(|cards| cards.iter().filter_map(since).max());
        let others = self.store.light();
        let by = self.runner.person(id);
        let work = self.store.change(id, |card| {
            if !may(card) {
                return None;
            }
            let own = placed(card);
            let at = since(card).unwrap_or((now() as i64).max(last.unwrap_or(0) + 1));
            let answers = answering(card);
            match kind {
                Kind::Say if !self.gives_way(card) => {
                    left(card);
                }
                _ => card.set(FIELD, Value::Null),
            }
            let work = make(card);
            let lane = work.lane(card);
            let all = (others.as_slice(), places.as_slice());
            let ahead = next(&held, all, lane, id).is_some();
            let room = held.room(card, lane, all).filter(|_| !ahead);
            let keeps = !held.closed && (answers || own == Some(lane));
            let any = || picked(card, &places, (&busy(&others, id), false));
            let place = room.or_else(|| any().filter(|_| keeps));
            if let Some(place) = place.filter(|_| !delivering(card) && work.after <= now()) {
                starting::begin(card, (&work.words(), &work.images), lane);
                self.stationed(card, &place, None);
                return Some(work);
            }
            wait(card, &work, (lane, at, &by));
            None
        });
        self.arranged(&mut held);
        drop(held);
        if let Some(work) = work.flatten() {
            self.begun(id, work);
        }
    }

    fn admitted(&self, card: &mut Card, place: &Place, lane: &str) -> Option<(Work, Person)> {
        let held = waits(card).cloned().unwrap_or(Value::Null);
        let work = Work::read(&held);
        let lapsed = self.lapses(card, &work);
        card.set(FIELD, Value::Null);
        if lapsed {
            rework::unwaited(card);
            return None;
        }
        starting::begin(card, (&work.words(), &work.images), lane);
        self.stationed(card, place, None);
        Some((work, authored(&held)))
    }

    pub(crate) fn admits(&self) {
        let places = self.places();
        let mut held = self.lanes.held();
        held.full = self.tidy.short(held.full);
        let mut all = Vec::new();
        for lane in LANES {
            let ready = |cards: &[Card]| next(&held, (cards, &places), lane, "");
            while let Some((id, place)) = self.store.look(ready) {
                let taken = self
                    .store
                    .change(&id, |card| self.admitted(card, &place, lane));
                all.extend(taken.flatten().map(|(work, by)| (id, work, by)));
            }
        }
        self.arranged(&mut held);
        drop(held);
        for (id, work, by) in all {
            self.runner.acting(&id, &by);
            self.begun(&id, work);
        }
        self.reviews_next();
    }

    pub(crate) fn builds_now(
        &self,
        id: &str,
        work: impl FnOnce() -> Result<(), String>,
    ) -> Option<Result<(), String>> {
        let places = self.places();
        let held = self.lanes.held();
        let cards = self.store.light();
        let all = (cards.as_slice(), places.as_slice());
        let ahead = next(&held, all, BUILD, id).is_some();
        let card = cards.iter().find(|card| card.id() == id)?;
        let place = held.room(card, BUILD, all).filter(|_| !ahead)?;
        self.store
            .change(id, |card| self.stationed(card, &place, None));
        Some(work())
    }

    pub(crate) fn fronted(&self, id: &str) -> bool {
        let mut held = self.lanes.held();
        let Some(at) = self.store.look(|cards| ahead(cards, id)) else {
            return false;
        };
        self.store.changed((id, false), |card| {
            if let Some(held) = within(&mut card.0, FIELD) {
                set(held, "at", Value::Number(at as f64));
            }
        });
        self.arranged(&mut held);
        true
    }

    pub(crate) fn unqueued(&self, id: &str) -> bool {
        let gone = self.store.edit(id, |card| queued(card)) == Some(true);
        if gone {
            self.store.change(id, |card| {
                if self.stops_fix(card) {
                    card.set(FIELD, Value::Null);
                    rework::unwaited(card);
                } else if left(card) {
                    card.say("state", "failed");
                    rework::unwaited(card);
                }
            });
            self.admits();
        }
        gone
    }
}

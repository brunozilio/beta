use super::{
    BUILD, FIELD, Held, LANES, Load, PAUSED, Standing, ahead, answering, left, load, next, placed,
    placed_at, queued, since, stands, wait, waiting_in, waits,
};
use crate::begins::{Kind, Work};
use crate::card::Card;
use crate::due::delivering;
use crate::flow::Flow;
use crate::machine::now;
use crate::queue::authored;
use crate::starting;
use crate::value::{figure, object, set, string, within};
use json::Value;

impl Flow {
    fn loads(&self, but: &str) -> [Load; 2] {
        self.store
            .look(|cards| LANES.map(|lane| load(cards, lane, but)))
    }

    fn arranged(&self, held: &mut Held) {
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
                    paused: held.pausing(),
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
            ];
            (lane, object(told))
        };
        let mut told: Vec<_> = loads.map(each).collect();
        told.push((PAUSED, string(held.paused_by())));
        object(told)
    }

    pub(crate) fn lanes_told(&self) -> Value {
        self.lanes_now(&self.lanes.held())
    }

    pub(crate) fn begins(&self, id: &str, kind: Kind, make: impl FnOnce(&mut Card) -> Work) {
        let mut held = self.lanes.held();
        held.full = self.tidy.short(held.full);
        let loads = self.loads(id);
        let last = self
            .store
            .look(|cards| cards.iter().filter_map(since).max());
        let by = self.runner.person(id);
        let work = self.store.change(id, |card| {
            let own = placed(card);
            let at = since(card).unwrap_or((now() as i64).max(last.unwrap_or(0) + 1));
            let answers = answering(card);
            match kind {
                Kind::Say => {
                    left(card);
                }
                _ => card.set(FIELD, Value::Null),
            }
            let work = make(card);
            let lane = work.lane(card);
            let load = loads[usize::from(lane == BUILD)];
            let fits = held.fits(lane, load) && load.queued == 0;
            let fits = fits || (!held.closed && (answers || own == Some(lane)));
            if fits && !delivering(card) && work.after <= now() {
                starting::begin(card, (&work.words(), &work.images), lane);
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

    pub(crate) fn admits(&self) {
        let mut held = self.lanes.held();
        held.full = self.tidy.short(held.full);
        let mut all = Vec::new();
        for lane in LANES {
            let ready = |cards: &[Card]| {
                let fits = held.fits(lane, load(cards, lane, ""));
                next(cards, lane).filter(|_| fits)
            };
            while let Some(id) = self.store.look(ready) {
                let taken = self.store.change(&id, |card| {
                    let held = waits(card).cloned().unwrap_or(Value::Null);
                    let work = Work::read(&held);
                    card.set(FIELD, Value::Null);
                    starting::begin(card, (&work.words(), &work.images), lane);
                    (work, authored(&held))
                });
                all.extend(taken.map(|(work, by)| (id, work, by)));
            }
        }
        self.arranged(&mut held);
        drop(held);
        for (id, work, by) in all {
            self.runner.acting(&id, &by);
            self.begun(&id, work);
        }
    }

    pub(crate) fn builds_now(
        &self,
        id: &str,
        work: impl FnOnce() -> Result<(), String>,
    ) -> Option<Result<(), String>> {
        let held = self.lanes.held();
        let [_, load] = self.loads(id);
        let fits = held.fits(BUILD, load) && load.queued == 0;
        fits.then(work)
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
                if left(card) {
                    card.say("state", "failed");
                }
            });
            self.admits();
        }
        gone
    }
}

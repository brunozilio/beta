use super::{
    BUILD, FIELD, FULL, Held, LANES, Load, answering, left, load, next, placed, placed_at, queued,
    since, told_to_build, wait, waiting_in, waits,
};
use crate::begins::{Kind, Work};
use crate::card::Card;
use crate::due::delivering;
use crate::flow::Flow;
use crate::machine::now;
use crate::queue::authored;
use crate::rework;
use crate::starting;
use crate::value::{figure, holds, object, whole};
use json::Value;

impl Flow {
    fn loads(&self, but: &str) -> [Load; 2] {
        self.store
            .look(|cards| LANES.map(|lane| load(cards, lane, but)))
    }

    fn sent_to_build(&self) {
        let leaves = |card: &Card| told_to_build(card) && rework::behind(card);
        let all: Vec<String> = self.store.look(|cards| {
            let found = cards.iter().filter(|card| leaves(card));
            found.map(|card| card.id().to_string()).collect()
        });
        for id in all {
            self.store.change(&id, |card| {
                if leaves(card) {
                    rework::queues(card);
                }
            });
        }
    }

    fn arranged(&self, held: &mut Held) {
        self.sent_to_build();
        for lane in LANES {
            let mut all: Vec<(i64, String, (i64, bool))> = self.store.look(|cards| {
                let own = cards.iter().filter(|card| waiting_in(card, lane));
                let each = |card: &Card| {
                    let place = waits(card).and_then(|held| whole(held, "place"));
                    let full = waits(card).is_some_and(|held| holds(held.get(FULL)));
                    let at = since(card).unwrap_or(0);
                    (at, card.id().to_string(), (place.unwrap_or(0), full))
                };
                own.map(each).collect()
            });
            all.sort();
            for (place, (_, id, before)) in (1..).zip(all) {
                let place = (place, held.full);
                if place != before {
                    self.store
                        .changed((&id, false), |card| placed_at(card, place));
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
        object(loads.map(each).collect())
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

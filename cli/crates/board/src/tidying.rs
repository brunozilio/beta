use crate::builds;
use crate::card::Card;
use crate::flow::Flow;
use crate::guarding::busy;
use crate::jobs::running;
use crate::lanes::queued;
use crate::machine::now;
use crate::owing::shipped;
use crate::queue::QUEUED;
use crate::tasks::{self, path_of, trees_of};
use crate::usage::Gauges;
use crate::value::{list, text};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;

const GIGA: u64 = 1024 * 1024 * 1024;
const LEAST: u64 = 2 * GIGA;
const MOST: u64 = 10 * GIGA;
const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;
const IDLE: u64 = 4 * HOUR;
const SOON: u64 = 5 * 1000;
const CLEARED: &str = "build clear";

type Looked = (f64, u64);

#[derive(Default)]
pub struct Tidy {
    gauges: OnceLock<Arc<dyn Gauges>>,
    looked: Mutex<HashMap<String, Looked>>,
    at: AtomicU64,
    on: AtomicBool,
}

fn floor(total: u64) -> u64 {
    (total / 10).clamp(LEAST, MOST)
}

fn scarce((used, total): (u64, u64), before: bool) -> bool {
    let floor = floor(total);
    let wanted = if before { floor / 4 * 5 } else { floor };
    total > 0 && total.saturating_sub(used) < wanted
}

impl Tidy {
    pub fn gauged(&self, gauges: Arc<dyn Gauges>) {
        let _ = self.gauges.set(gauges);
    }

    pub(crate) fn short(&self, before: bool) -> bool {
        let disk = self.gauges.get().map(|gauges| gauges.disk());
        disk.is_some_and(|disk| disk.is_ok_and(|disk| scarce(disk, before)))
    }

    fn begins(&self, low: bool, at: u64) -> bool {
        let wait = if low { SOON } else { MINUTE };
        if at.saturating_sub(self.at.load(Ordering::SeqCst)) < wait {
            return false;
        }
        !self.on.swap(true, Ordering::SeqCst)
    }

    fn ends(&self) {
        self.at.store(now(), Ordering::SeqCst);
        self.on.store(false, Ordering::SeqCst);
    }

    fn news(&self, card: &Card, at: u64) -> bool {
        let looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        looked.get(card.id()).is_none_or(|(updated, when)| {
            *updated != card.updated() || at.saturating_sub(*when) >= HOUR
        })
    }

    fn saw(&self, card: &Card, at: u64) {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        looked.insert(card.id().to_string(), (card.updated(), at));
    }
}

fn stands(card: &Card) -> bool {
    trees_of(card).iter().any(|tree| path_of(tree).exists())
}

impl Flow {
    fn rests(&self, card: &Card, low: bool) -> bool {
        let id = card.id();
        let waits = queued(card) || !list(&card.0, QUEUED).is_empty();
        let opinion = card.0.get("opinion");
        busy(card).is_none()
            && !card.works()
            && running(card) == 0
            && (low || !waits)
            && !opinion.is_some_and(|opinion| text(opinion, "state") == "running")
            && !self.runner.alive(id)
            && !self.errands.on(id)
    }

    pub(crate) fn unbuilt(&self, id: &str, low: bool) -> bool {
        let Ok(card) = self.card(id) else {
            return false;
        };
        let tasks = self.data.join(toolbox::tasks::FOLDER);
        let found = builds::found(&self.programs, &card, &tasks);
        let taken = self.lanes.still(|| {
            let rests = |card: Card| self.rests(&card, low);
            self.card(id).is_ok_and(rests).then(|| {
                let each = |path: &PathBuf| {
                    let name = self.random.uuid();
                    builds::taken(&self.data, &tasks, (path, &name))
                };
                found.iter().map(each).collect::<Vec<_>>()
            })
        });
        let taken = taken.unwrap_or_else(|| vec![None]);
        if taken.contains(&Some(true)) {
            self.did(id, CLEARED, &[]);
        }
        taken.iter().all(Option::is_some)
    }

    fn dropped(&self, id: &str) {
        self.lanes.still(|| {
            let card = self.card(id).ok();
            let card = card.filter(|card| shipped(card) && self.rests(card, false));
            if let Some(card) = card {
                tasks::drop_kept(&self.programs, &card);
            }
        });
    }

    pub(crate) fn tidied(&self, low: bool) {
        builds::emptied(&self.data);
        let mut all = self.store.all();
        all.reverse();
        for card in all.iter().filter(|card| stands(card)) {
            if low && !self.tidy.short(true) {
                break;
            }
            let (at, over) = (now(), shipped(card));
            let old = at.saturating_sub(card.updated() as u64) >= IDLE;
            if !(low || over || old) || !self.rests(card, low) || !self.tidy.news(card, at) {
                continue;
            }
            if self.unbuilt(card.id(), low) {
                builds::emptied(&self.data);
                if over {
                    self.dropped(card.id());
                }
                self.tidy.saw(card, at);
            }
        }
    }

    pub(crate) fn tidies(&self) {
        let low = self.lanes.full();
        if !self.tidy.begins(low, now()) {
            return;
        }
        let flow = self.clone();
        thread::spawn(move || {
            flow.tidied(low);
            flow.tidy.ends();
        });
    }
}

#[cfg(test)]
mod tests;

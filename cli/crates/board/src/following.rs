use crate::card::Card;
use crate::flow::Flow;
use crate::machine::now;
use crate::tasks::trees_of;
use crate::trouble::open;
use crate::value::text;
use json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

pub const TICK: Duration = Duration::from_secs(1);
const FIRST: [u64; 3] = [5_000, 10_000, 20_000];
const OFTEN: u64 = 15_000;
const GUESSED: usize = 40;
const RUNNING: usize = 240;

struct Due {
    at: u64,
    tries: usize,
}

#[derive(Default)]
pub struct Following(Mutex<HashMap<String, Due>>);

pub fn wait(tries: usize, card: &Card) -> Option<u64> {
    let trees = trees_of(card);
    let pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    let mut open = pulls.filter(|pull| open(pull)).peekable();
    open.peek()?;
    if let Some(first) = FIRST.get(tries) {
        return Some(*first);
    }
    let unsettled = |pull: &Value| {
        let running = text(pull, "checks") == "pending" && tries < RUNNING;
        running || (text(pull, "mergeable") == "UNKNOWN" && tries < GUESSED)
    };
    open.any(unsettled).then_some(OFTEN)
}

impl Following {
    fn held<T>(&self, work: impl FnOnce(&mut HashMap<String, Due>) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn soon(&self, id: &str) {
        let due = Due {
            at: now() + FIRST[0],
            tries: 0,
        };
        self.held(|all| all.insert(id.to_string(), due));
    }

    pub fn looked(&self, card: &Card, read: bool) {
        self.held(|all| {
            let tries = all.get(card.id()).map(|due| due.tries + 1);
            let tries = tries.unwrap_or(FIRST.len());
            match wait(tries, card).filter(|_| read) {
                Some(wait) => {
                    let at = now() + wait;
                    all.insert(card.id().to_string(), Due { at, tries });
                }
                None => {
                    all.remove(card.id());
                }
            }
        });
    }

    fn due(&self, at: u64) -> Vec<String> {
        self.held(|all| {
            let due = all.iter().filter(|(_, due)| due.at <= at);
            due.map(|(id, _)| id.clone()).collect()
        })
    }
}

impl Flow {
    pub(crate) fn looks_on(&self, card: &Card) {
        let read = self.delivery.looked(self, card);
        self.confirms(card.id());
        if read {
            self.presses_on(card.id());
        }
    }

    pub(crate) fn follow(&self) {
        let following = &self.delivery.following;
        for id in following.due(now()) {
            match self.card(&id) {
                Ok(card) if followed(&card) => self.looks_on(&card),
                _ => following.held(|all| {
                    all.remove(&id);
                }),
            }
        }
    }
}

pub fn followed(card: &Card) -> bool {
    let merged = |pull: &&Value| text(pull, "state") == "MERGED";
    let trees = trees_of(card);
    let pulls: Vec<&Value> = trees
        .iter()
        .filter_map(|tree| tree.get("pull"))
        .filter(|pull| **pull != Value::Null)
        .collect();
    let awaited = pulls.iter().any(|pull| open(pull));
    let landed = !pulls.is_empty() && pulls.iter().all(merged);
    let any = awaited || (landed && !card.is("column", "done"));
    any && !card.text("worktree").is_empty()
}

#[cfg(test)]
mod tests;

use crate::board::Board;
use crate::card::Card;
use crate::fixing::prompts::{repairing, resolving, was};
use crate::flow::Flow;
use crate::guarding::free;
use crate::lanes;
use crate::machine::now;
use crate::queue::{QUEUED, Waiting};
use crate::resuming::{asking, sent_back};
use crate::routes::{Call, Told, refuse};
use crate::syncing;
use crate::tasks::{path_of, trees_of};
use crate::trouble::{CHECKS, CONFLICT, conflicting, failing, open, target};
use crate::value::{figure, list, object, string, text};
use json::Value;

pub const FIXING: &str = "fixing";
pub const RESOLVE: &str = "Resolve the conflict with the base branch";
pub const REPAIR: &str = "Fix the failing checks";

fn troubled(card: &Card, bad: fn(&Value) -> bool) -> Vec<(Value, Value)> {
    let with = |wanted: fn(&Value) -> bool| -> Vec<(Value, Value)> {
        let trees = trees_of(card).into_iter();
        let pull = |tree: Value| {
            let pull = tree.get("pull").filter(|pull| wanted(pull)).cloned()?;
            Some((tree, pull))
        };
        trees.filter_map(pull).collect()
    };
    match with(bad) {
        found if found.is_empty() => with(open),
        found => found,
    }
}

fn needed(card: &Card, bad: fn(&Value) -> bool) -> bool {
    let trees = trees_of(card);
    trees.iter().any(|tree| tree.get("pull").is_some_and(bad))
}

fn waits(card: &Card) -> bool {
    let queued = list(&card.0, QUEUED);
    lanes::queued(card) || queued.iter().any(|each| fix(text(each, "text")))
}

pub fn fix(words: &str) -> bool {
    words == RESOLVE || words == REPAIR
}

fn active(card: &Card) -> bool {
    waits(card) || (!text_of(card).is_empty() && !card.is("state", "failed"))
}

fn text_of(card: &Card) -> &str {
    card.0.get(FIXING).map_or("", |fixing| text(fixing, "what"))
}

pub fn spoken_over(card: &mut Card, words: &str) {
    if !fix(words) && !waits(card) && !text_of(card).is_empty() {
        card.set(FIXING, Value::Null);
    }
}

pub fn settling(card: &Card) -> bool {
    card.is("state", "idle") && !waits(card) && !text_of(card).is_empty()
}

pub fn dropped(card: &mut Card) {
    if !waits(card) {
        card.set(FIXING, Value::Null);
    }
}

pub fn unqueued(card: &mut Card, item: &Value) {
    if fix(text(item, "text")) {
        dropped(card);
    }
}

impl Flow {
    fn mended(&self, id: &str) {
        self.store.change(id, |card| card.set(FIXING, Value::Null));
    }

    pub(crate) fn tried(&self, id: &str, line: &str) {
        if was(line) {
            self.mended(id);
        }
    }

    pub(crate) fn repaired(&self, card: &Card, words: String) -> Result<String, String> {
        match words.as_str() {
            RESOLVE => {
                let programs = self.programs_for(card)?;
                for (tree, _) in troubled(card, conflicting) {
                    syncing::fetch(&programs, &path_of(&tree), target(&tree))?;
                }
                Ok(resolving(card))
            }
            REPAIR => Ok(repairing(card)),
            _ => Ok(words),
        }
    }
}

impl Board {
    pub(crate) fn fix_call(&self, call: &Call, card: &Card) -> Told {
        let what = text(&call.body, "what");
        let (bad, words): (fn(&Value) -> bool, &str) = match what {
            CONFLICT => (conflicting, RESOLVE),
            CHECKS => (failing, REPAIR),
            _ => return Err(refuse(400, "pick what to fix: conflict or checks")),
        };
        if !needed(card, bad) {
            return Err(refuse(409, "the pull request no longer needs that"));
        }
        if active(card) {
            return Err(refuse(409, "the agent is already on it"));
        }
        let sent_back = sent_back(card) && !self.flow.runner.running(call.id);
        if sent_back && asking(card) {
            free(card)?;
        }
        let marked = object(vec![("what", string(what)), ("at", figure(now()))]);
        self.flow
            .store
            .change(call.id, |card| card.set(FIXING, marked));
        if self.flow.runner.running(call.id) || (card.is("state", "waiting") && !sent_back) {
            let waiting = Waiting {
                text: words.to_string(),
                images: Vec::new(),
                effort: card.text("effort").to_string(),
                by: call.person.clone(),
            };
            if let Err(why) = self.flow.enqueue(call.id, &waiting) {
                self.flow.mended(call.id);
                return Err(refuse(400, &why));
            }
        } else {
            let effort = card.text("effort");
            self.flow.heard(call.id, (words, Vec::new()), effort);
        }
        self.after(call, Ok(()))
    }
}

mod prompts;

#[cfg(test)]
mod tests;

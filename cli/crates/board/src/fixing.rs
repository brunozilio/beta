use crate::begins::{Kind, Work};
use crate::board::Board;
use crate::card::{Card, item_id};
use crate::fixing::prompts::{repairing, resolving, was};
use crate::flow::Flow;
use crate::guarding::free;
use crate::lanes;
use crate::machine::now;
use crate::queue::{QUEUED, Waiting};
use crate::resuming::{asking, sent_back};
use crate::routes::{Call, Told, missing, refuse};
use crate::starting;
use crate::syncing;
use crate::tasks::{path_of, trees_of};
use crate::trouble::{CHECKS, CONFLICT, conflicting, failing, open, target};
use crate::value::{figure, holds, list, object, set, string, text, within};
use json::Value;

pub const FIXING: &str = "fixing";
const ALONE: &str = "alone";
const BEGUN: &str = "begun";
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

type Bad = fn(&Value) -> bool;

fn known(what: &str) -> Option<(Bad, &'static str)> {
    match what {
        CONFLICT => Some((conflicting, RESOLVE)),
        CHECKS => Some((failing, REPAIR)),
        _ => None,
    }
}

fn marked(what: &str, alone: bool) -> Value {
    object(vec![
        ("id", string(item_id())),
        ("what", string(what)),
        ("at", figure(now())),
        (ALONE, Value::Bool(alone)),
    ])
}

pub fn trouble(card: &Card) -> Option<&'static str> {
    let bad = |what: &&str| known(what).is_some_and(|(bad, _)| needed(card, bad));
    [CONFLICT, CHECKS].into_iter().find(bad)
}

pub fn alone(card: &Card) -> bool {
    let fixing = card.0.get(FIXING);
    active(card) && fixing.is_some_and(|fixing| holds(fixing.get(ALONE)))
}

fn request<'a>(card: &Card, said: &'a str) -> Option<(&'a str, &'static str)> {
    let asks = |what: &'static str| {
        let (_, words) = known(what)?;
        let before = said.strip_suffix(words)?;
        if before.is_empty() {
            return Some((before, what));
        }
        let before = before.strip_suffix("\n\n")?;
        let before = if fix(before) { "" } else { before };
        (text_of(card) == what).then_some((before, what))
    };
    [CONFLICT, CHECKS].into_iter().find_map(asks)
}

pub fn attempt<'a>(card: &'a Card, said: &str) -> &'a str {
    let own = |what: &str| alone(card) && text_of(card) == what;
    match request(card, said).filter(|(_, what)| own(what)) {
        Some(_) => card.0.get(FIXING).map_or("", |fixing| text(fixing, "id")),
        None => "",
    }
}

pub fn said_before<'a>(card: &Card, said: &'a str) -> &'a str {
    let before = request(card, said).map_or(said, |(before, _)| before);
    if attempt(card, said).is_empty() {
        said
    } else {
        before
    }
}

pub fn unsent(card: &mut Card) {
    let Some(work) = starting::starting(card).map(Work::read) else {
        return;
    };
    if let Some((before, _)) = request(card, &work.text) {
        starting::missed(card, (before, &work.images));
    }
}

pub fn waits_alone(card: &Card, work: &Work) -> Option<&'static str> {
    let (_, what) = request(card, &work.text)?;
    let own = !work.fix.is_empty() && attempt(card, &work.text) == work.fix;
    own.then_some(what)
}

pub fn has_begun(card: &Card) -> bool {
    let fixing = card.0.get(FIXING);
    fixing.is_some_and(|fixing| holds(fixing.get(BEGUN)))
}

pub fn begins(card: &mut Card) {
    if let Some(fixing) = within(&mut card.0, FIXING) {
        set(fixing, BEGUN, Value::Bool(true));
    }
}

pub fn lapsed(card: &mut Card, work: &Work) {
    let before = request(card, &work.text).map_or("", |(before, _)| before);
    card.set(FIXING, Value::Null);
    starting::missed(card, (before, &work.images));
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
        let Some((before, what)) = request(card, &words) else {
            return Ok(words);
        };
        let asked = match what {
            CONFLICT => {
                let programs = self.programs_for(card)?;
                for (tree, _) in troubled(card, conflicting) {
                    syncing::fetch(&programs, &path_of(&tree), target(&tree))?;
                }
                resolving(card)
            }
            _ => repairing(card),
        };
        Ok(match before {
            "" => asked,
            before => format!("{before}\n\n{asked}"),
        })
    }

    pub(crate) fn fixes_alone(&self, id: &str, what: &str, may: impl FnOnce(&mut Card) -> bool) {
        let Some((bad, words)) = known(what) else {
            return;
        };
        let may = |card: &mut Card| {
            let may = needed(card, bad) && !active(card) && may(card);
            if may {
                card.set(FIXING, marked(what, true));
            }
            may
        };
        let make = |card: &mut Card| {
            let (text, images) = starting::joined(card, (words.to_string(), Vec::new()));
            Work {
                images,
                fix: attempt(card, &text).to_string(),
                ..Work::new(Kind::Say, text)
            }
        };
        self.begins_if(id, Kind::Say, (may, make));
    }
}

impl Board {
    pub(crate) fn fix_call(&self, call: &Call) -> Told {
        let what = text(&call.body, "what");
        let why = "pick what to fix: conflict or checks";
        let (bad, words) = known(what).ok_or_else(|| refuse(400, why))?;
        let running = self.flow.runner.running(call.id);
        let begun = self.flow.store.changed((call.id, false), |card| {
            if !needed(card, bad) {
                return Err(refuse(409, "the pull request no longer needs that"));
            }
            if active(card) {
                return Err(refuse(409, "the agent is already on it"));
            }
            let sent_back = sent_back(card) && !running;
            if sent_back && asking(card) {
                free(card)?;
            }
            card.set(FIXING, marked(what, false));
            Ok((card.clone(), sent_back))
        });
        let (card, sent_back) = begun.ok_or_else(missing)??;
        let waiting = Waiting::of(words, card.text("effort"), call.person);
        if self.flow.runner.running(call.id) || (card.is("state", "waiting") && !sent_back) {
            if let Err(why) = self.flow.enqueue(call.id, &waiting) {
                self.flow.mended(call.id);
                return Err(refuse(400, &why));
            }
        } else {
            self.flow.heard(call.id, waiting);
        }
        self.after(call, Ok(()))
    }
}

mod prompts;

#[cfg(test)]
mod tests;

use crate::board::Board;
use crate::card::Card;
use crate::concluding::{concluded, unopened};
use crate::console::offered;
use crate::flow::Flow;
use crate::guarding::free;
use crate::routes::{Call, Refused, Told, refuse};
use crate::tasks;
use crate::tiers::{REVIEW, part};
use crate::value::{holds, object, set, string, text, within};
use json::Value;

pub const ROUTE: &str = "POST /api/cards/:id/reviewed";
pub const OFF: &str = "off";
pub const GATE: &str = "gate";
pub const PRINT: &str = "print";
pub const SEEN: &str = "read";
pub const FAILED: &str = "failed";
pub const STEP: &str = "step";
pub const BROKE: &str = "broke";
pub const DONE: &str = "done";
pub const MOVED: &str = "the changes moved since; reload the review";

pub fn gated(card: &Card) -> bool {
    holds(card.0.get(GATE))
}

pub fn opens(card: &mut Card) {
    if !gated(card) {
        card.set(GATE, object(vec![(PRINT, string(""))]));
    }
}

pub fn clears(card: &mut Card) {
    card.set(GATE, Value::Null);
    card.set(crate::opinion::KEY, Value::Null);
}

pub fn told<'a>(card: &'a Card, name: &str) -> &'a str {
    card.0.get(GATE).map_or("", |gate| text(gate, name))
}

pub fn tell(card: &mut Card, name: &str, print: &str) {
    if let Some(gate) = within(&mut card.0, GATE).filter(|gate| **gate != Value::Null) {
        set(gate, name, string(print));
    }
}

pub(crate) fn fails(card: &mut Card, why: &str) {
    tell(card, FAILED, why);
    for name in [STEP, BROKE] {
        if !told(card, name).is_empty() {
            tell(card, name, "");
        }
    }
}

pub(crate) fn woken(card: &mut Card) {
    if !told(card, STEP).is_empty() {
        tell(card, STEP, "");
    }
}

pub(crate) fn review_choice(card: &Card) -> &str {
    let tiers = card.0.get("tiers");
    tiers.map_or("", |tiers| part(tiers, REVIEW, "model"))
}

impl Flow {
    pub(crate) fn reviewer(&self, card: &Card) -> Option<String> {
        let model = review_choice(card);
        (!model.is_empty() && model != OFF && offered(model)).then(|| model.to_string())
    }
}

impl Board {
    pub(crate) fn reviewed(&self, call: &Call, card: &Card) -> Told {
        let print = text(&call.body, PRINT);
        let ends = |card: &Card| holds(call.body.get("on")) && unopened(card);
        let known = print == told(card, PRINT);
        let now = || crate::opinion::print(&tasks::changes(&self.flow.programs, card));
        if print.is_empty() || !gated(card) || (!known && print != now()) {
            return Err(refuse(409, MOVED));
        }
        let done = if holds(call.body.get("on")) {
            print
        } else {
            ""
        };
        let claim = self.flow.store.change(call.id, |card| {
            if ends(card) {
                free(card)?;
            }
            tell(card, PRINT, print);
            tell(card, DONE, done);
            Ok::<_, Refused>(concluded(card))
        });
        self.flow.opening(call.id, claim.transpose()?.flatten());
        self.after(call, Ok(()))
    }
}

#[cfg(test)]
mod tests;

use crate::board::Board;
use crate::card::Card;
use crate::concluding::{concluded, unopened};
use crate::console::offered;
use crate::flow::Flow;
use crate::guarding::free;
use crate::owners::{Allowed, Owner};
use crate::routes::{Call, Refused, Told, refuse};
use crate::settings::own_review;
use crate::tasks;
use crate::value::{holds, object, set, string, text, within};
use json::Value;

pub const ROUTE: &str = "POST /api/cards/:id/reviewed";
pub const OFF: &str = "off";
const GATE: &str = "gate";
pub const PRINT: &str = "print";
pub const SEEN: &str = "read";
pub const FAILED: &str = "failed";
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

impl Flow {
    pub(crate) fn review_choice(&self, card: &Card, owner: Option<&Owner>) -> String {
        let task = card.0.get("tiers").and_then(|tiers| tiers.get("review"));
        let task = task.map_or("", |review| text(review, "model"));
        if !task.is_empty() {
            return task.to_string();
        }
        let owner = owner.filter(|owner| !owner.runs_it);
        let Some(owner) = owner else {
            return self.delivery.settings(self).review;
        };
        let own = own_review(&owner.folder(&self.delivery.home));
        if !own.is_empty() {
            return own;
        }
        let allowed = Allowed::load(&self.data);
        match allowed.is_ok_and(|allowed| allowed.to(owner, true).shared) {
            true => self.delivery.settings(self).review,
            false => String::new(),
        }
    }

    pub(crate) fn reviewer(&self, card: &Card) -> Option<String> {
        let model = self.review_choice(card, Owner::of(card).as_ref());
        let named = !model.is_empty() && model != OFF && offered(&model);
        named.then_some(model)
    }
}

impl Board {
    pub(crate) fn reviewed(&self, call: &Call, card: &Card) -> Told {
        let print = text(&call.body, PRINT);
        let ends = |card: &Card| holds(call.body.get("on")) && unopened(card);
        let known = !ends(card) && print == told(card, PRINT);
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

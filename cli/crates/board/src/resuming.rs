use crate::asks::pending;
use crate::card::{Card, mode_for, spoken};
use crate::concluding::unopened;
use crate::events::pending_dialog;
use crate::flow::Flow;
use crate::guarding::free;
use crate::making::made;
use crate::moding::chosen;
use crate::people::Person;
use crate::probing::STUCK;
use crate::review::ONLY_OPERATORS;
use crate::routes::{Refused, refuse};
use crate::tasks::trees_of;
use crate::trouble::open;
use crate::value::text;
use access::Role;
use json::Value;

pub const CARRY_ON: &str = "Carry on from where you stopped";
const BACK: &str = "Back to the delivery; the plan accepted before still stands";
const NOWHERE: &str = "this task has no open pull request to go back to";

fn accepted_plan(card: &Card) -> Option<String> {
    let approved = |item: &Value| {
        text(item, "kind") == "verdict" && item.get("approved") == Some(&Value::Bool(true))
    };
    let at = card.items().iter().rposition(approved)?;
    let mut before = card.items()[..at].iter().rev();
    let plan = before.find(|item| text(item, "kind") == "plan");
    Some(plan.map_or("", |plan| text(plan, "plan")).to_string())
}

pub fn plan_to_judge(card: &Card) -> String {
    let accepted = accepted_plan(card).filter(|plan| !plan.is_empty());
    accepted.unwrap_or_else(|| card.text("plan").to_string())
}

pub fn building(card: &Card) -> bool {
    let past = !matches!(card.text("column"), "backlog" | "planning");
    made(card).is_none()
        && past
        && (card.is("planState", "accepted") || accepted_plan(card).is_some())
}

pub fn mode_of(card: &Card) -> &'static str {
    let column = card.text("column");
    let planning = made(card).is_none() && matches!(column, "backlog" | "planning");
    match chosen(card).filter(|_| !planning) {
        Some(mode) => mode,
        None if building(card) || made(card).is_some() => mode_for("working"),
        None => mode_for(column),
    }
}

pub fn rested(card: &mut Card) -> bool {
    let usual = match card.text("column") {
        "working" => mode_of(card),
        column => mode_for(column),
    };
    let other = !card.works() && !card.is("state", "waiting") && !card.is("mode", usual);
    if other {
        card.say("mode", usual);
    }
    other
}

fn stands(card: &mut Card) {
    let plan = accepted_plan(card).unwrap_or_default();
    if !plan.is_empty() {
        card.say("plan", &plan);
    }
    card.say("planState", "accepted");
}

pub fn unplanned(card: &mut Card) {
    match building(card) {
        true => stands(card),
        false => card.say("planState", "none"),
    }
}

pub fn sent_back(card: &Card) -> bool {
    let trees = trees_of(card);
    let mut pulls = trees.iter().filter_map(|tree| tree.get("pull"));
    card.is("column", "planning")
        && accepted_plan(card).is_some()
        && (unopened(card) || pulls.any(open))
}

pub fn asking(card: &Card) -> bool {
    pending(card, None).is_some() || pending_dialog(card.items())
}

pub fn back(card: &mut Card) {
    card.say("column", "review");
    card.say("mode", mode_for("review"));
    card.say("state", "idle");
    card.set(STUCK, Value::Null);
    stands(card);
    card.push(spoken("note", BACK));
}

impl Flow {
    pub(crate) fn returned(&self, by: &Person, id: &str) -> Result<(), Refused> {
        if !by.is_at_least(Role::Operator) {
            return Err(refuse(403, ONLY_OPERATORS));
        }
        let card = self.card(id)?;
        if !sent_back(&card) {
            return Err(refuse(409, NOWHERE));
        }
        let judged = pending(&card, None).is_none_or(|ask| text(ask, "ask") == "review");
        if card.is("state", "running") || !judged || pending_dialog(card.items()) {
            free(&card)?;
        }
        self.runner.halt(id);
        self.store.change(id, back);
        self.unprototyped(id);
        Ok(())
    }
}

mod prompts;

pub use prompts::standing;

#[cfg(test)]
mod tests;

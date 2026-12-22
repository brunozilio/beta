use crate::card::Card;
use crate::due::{claimed, summary};
use crate::flow::Flow;
use crate::git;
use crate::issuing::{self, Stage};
use crate::opinion::{cleared, print};
use crate::owing::{READING, owe};
use crate::reviewing::{DONE, FAILED, PRINT, SEEN, gated, opens, tell, told};
use crate::tasks::{self, path_of, trees_of};
use crate::titles;
use crate::value::{cut, holds, list, object, text, whole};
use json::Value;

const EMPTY: &str = "No commits on the branch, so there is nothing to review";
const UNOPENED: &str = "there is nothing on the branch to open a pull request with";
const WHY: usize = 400;
const TURNS: [&str; 4] = ["user", "verdict", "result", "error"];

fn bare(pull: Option<&Value>) -> bool {
    pull.is_none_or(|pull| *pull == Value::Null)
}

fn alone(card: &Card) -> bool {
    let trees = trees_of(card);
    let bares = trees.iter().all(|tree| bare(tree.get("pull")));
    !trees.is_empty() && bares && bare(card.0.get("pull"))
}

pub fn unopened(card: &Card) -> bool {
    gated(card) && alone(card)
}

pub fn reviews(card: &Card) -> bool {
    unopened(card) && card.is("column", "review")
}

pub fn skipped(card: &Card) -> bool {
    alone(card) && !over(card)
}

pub fn over(card: &Card) -> bool {
    let print = told(card, PRINT);
    let read = told(card, DONE) == print || cleared(card);
    reviews(card) && card.is("state", "idle") && !print.is_empty() && read
}

pub fn unclaimed(card: &Card) -> bool {
    over(card) && told(card, FAILED).is_empty()
}

pub fn concluded(card: &mut Card) -> Option<String> {
    if over(card) { claimed(card) } else { None }
}

pub fn built(card: &Card) -> String {
    let approved = |item: &Value| text(item, "kind") == "verdict" && holds(item.get("approved"));
    let from = card.items().iter().rposition(approved);
    let mut after = card
        .items()
        .iter()
        .skip(from.map_or(usize::MAX, |at| at + 1));
    let answer =
        after.find(|item| text(item, "kind") == "result" && !text(item, "text").is_empty());
    answer.map_or_else(|| summary(card), |item| text(item, "text").to_string())
}

pub fn waited(card: &Card) -> bool {
    let turns = |item: &&Value| TURNS.contains(&text(item, "kind"));
    let last = card.items().iter().rev().find(turns);
    let runs = |job: &Value| text(job, "state") == "running";
    let count = |name| whole(&card.0, name).unwrap_or(0);
    matches!(card.text("column"), "working" | "review")
        && card.is("state", "idle")
        && card.is("planState", "accepted")
        && !card.text("worktree").is_empty()
        && !gated(card)
        && alone(card)
        && last.is_some_and(|item| text(item, "kind") == "result")
        && !list(&card.0, "jobs").iter().any(runs)
        && count("added") + count("removed") > 0
}

impl Flow {
    pub(crate) fn carried(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let pull = card.0.get("pull").is_some_and(|pull| *pull != Value::Null);
        match pull && card.is("state", "idle") {
            true => self.delivery.publish(self, id),
            false if reviews(&card) && card.is("state", "idle") => self.begin_review(id),
            false => Ok(()),
        }
    }

    pub(crate) fn begin_review(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let trees = trees_of(&card);
        if trees.is_empty() || card.text("worktree").is_empty() {
            return self.delivery.deliver(self, id, &summary(&card));
        }
        let programs = &self.programs_for(&card)?;
        let subject = titles::subject(&titles::told(&card));
        let mut ahead = 0;
        for tree in &trees {
            let path = path_of(tree);
            if git::dirty(programs, &path) {
                git::commit_all(programs, &path, &subject)?;
            }
            ahead += git::ahead(programs, &path, text(tree, "base"));
        }
        let begins = !card.is("column", "review") || !gated(&card);
        if begins && ahead == 0 {
            self.note(id, EMPTY);
            return Ok(());
        }
        self.store.change(id, |card| {
            card.say("column", "review");
            opens(card);
            tell(card, FAILED, "");
            owe(card, READING, object(Vec::new()));
            if begins {
                issuing::due(card, Stage::Reviewed, None);
            }
        });
        if begins {
            self.issue_moved(id, false);
        }
        Ok(())
    }

    pub(crate) fn opens_pulls(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let now = print(&tasks::changes(&self.programs, &card));
        if over(&card) && now != told(&card, PRINT) {
            self.store
                .changed((id, false), |card| owe(card, READING, object(Vec::new())));
            return Ok(());
        }
        let done = self.delivery.deliver(self, id, &built(&card));
        self.store.change(id, |card| {
            let why = match &done {
                Err(why) => why,
                Ok(()) if reviews(card) => UNOPENED,
                Ok(()) => "",
            };
            tell(card, FAILED, &cut(why, WHY));
        });
        done
    }

    pub(crate) fn opening(&self, id: &str, claim: Option<String>) {
        let Some(which) = claim else {
            return;
        };
        self.store.put(id);
        self.background(id, move |flow, id| {
            let _ = flow.opens_pulls(id);
            flow.paid(id, &which);
            flow.read_due(id);
            Ok(())
        });
    }

    pub(crate) fn concludes(&self, id: &str) {
        if self.card(id).is_ok_and(|card| unclaimed(&card)) {
            let claim = self.store.changed((id, false), concluded);
            self.opening(id, claim.flatten());
        }
    }

    pub(crate) fn awaits_review(&self, id: &str) {
        let Some(card) = self.card(id).ok().filter(waited) else {
            return;
        };
        let now = print(&tasks::changes(&self.programs, &card));
        self.store.changed((id, false), |card| {
            if waited(card) {
                card.say("column", "review");
                opens(card);
                tell(card, PRINT, &now);
                tell(card, SEEN, &now);
            }
        });
    }
}

#[cfg(test)]
mod tests;

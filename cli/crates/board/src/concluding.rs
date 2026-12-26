use crate::card::Card;
use crate::delivery::keep;
use crate::due::{claimed, summary};
use crate::flow::Flow;
use crate::git;
use crate::github;
use crate::issuing::{self, Stage};
use crate::lanes::queued;
use crate::machine::Programs;
use crate::opinion::{cleared, print};
use crate::owing::{READING, owe};
use crate::pulls;
use crate::reviewing::{DONE, FAILED, MOVED, PRINT, SEEN, fails, gated, opens, tell, told, woken};
use crate::reviving::LAP;
use crate::stays::had;
use crate::tasks::{self, home_of, path_of, trees_of};
use crate::titles;
use crate::value::{cut, holds, list, object, set, text, whole};
use json::Value;

pub(crate) const EMPTY: &str = "No commits on the branch, so there is nothing to review";
const UNOPENED: &str = "there is nothing on the branch to open a pull request with";
pub const MISSING: &str = "another repository of this task has no pull request yet; open it too";
const WHY: usize = 400;
const TURNS: [&str; 4] = ["user", "verdict", "result", "error"];

fn bare(pull: Option<&Value>) -> bool {
    pull.is_none_or(|pull| *pull == Value::Null)
}

pub(crate) fn alone(card: &Card) -> bool {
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

pub fn read(card: &Card) -> bool {
    let print = told(card, PRINT);
    !print.is_empty() && (told(card, DONE) == print || cleared(card))
}

pub fn publishable(card: &Card) -> bool {
    !alone(card)
}

pub fn over(card: &Card) -> bool {
    reviews(card) && card.is("state", "idle") && !queued(card) && read(card)
}

pub fn unclaimed(card: &Card) -> bool {
    over(card) && told(card, FAILED).is_empty()
}

pub fn concluded(card: &mut Card) -> Option<String> {
    if over(card) { claimed(card) } else { None }
}

pub fn built(card: &Card) -> String {
    let approved = |item: &Value| text(item, "kind") == "verdict" && holds(item.get("approved"));
    let lap = card.text(LAP);
    let starts = |item: &Value| approved(item) || (!lap.is_empty() && text(item, "id") == lap);
    let from = card.items().iter().rposition(starts);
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
        && !queued(card)
        && alone(card)
        && last.is_some_and(|item| text(item, "kind") == "result")
        && !list(&card.0, "jobs").iter().any(runs)
        && count("added") + count("removed") > 0
}

impl Flow {
    pub(crate) fn carried(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if queued(&card) {
            return Ok(());
        }
        if card.is("state", "idle") && self.uncleaned(&card) {
            return Ok(());
        }
        let pull = card.0.get("pull").is_some_and(|pull| *pull != Value::Null);
        match pull && card.is("state", "idle") {
            true => {
                self.delivery.publish(self, id)?;
                match self.card(id)?.is("column", "working") {
                    true => self.delivery.deliver(self, id, &built(&card)),
                    false => Ok(()),
                }
            }
            false => {
                let built = card.is("column", "working") && card.is("planState", "accepted");
                match card.is("state", "idle") && (built || reviews(&card)) {
                    true => self.begin_review(id),
                    false => Ok(()),
                }
            }
        }
    }

    fn recognised(&self, programs: &Programs, card: &Card) -> bool {
        let (id, mut trees) = (card.id(), trees_of(card));
        let mut found = Vec::new();
        for tree in &mut trees {
            let seen = github::view(programs, &home_of(tree), text(tree, "branch"));
            if let Some(seen) = seen.filter(|seen| text(seen, "state") != "CLOSED") {
                found.push((pulls::opened(&seen, tree), seen.clone()));
                set(tree, "pull", seen);
            }
        }
        let Some((_, first)) = found.first().cloned() else {
            return false;
        };
        let missing = trees.iter().any(|tree| {
            bare(tree.get("pull")) && git::ahead(programs, &path_of(tree), text(tree, "base")) > 0
        });
        let urls: Vec<&str> = found.iter().map(|(_, seen)| text(seen, "url")).collect();
        let words = format!("Pull request opened by the agent: {}", urls.join(" "));
        let again = gated(card) || had(&card.0, "review");
        self.store.change(id, |card| {
            keep(card, &trees);
            card.set("pull", first);
            card.say("column", "review");
            opens(card);
            fails(card, if missing { MISSING } else { "" });
            issuing::due(card, Stage::Reviewed, Some(&words));
            found.into_iter().for_each(|(told, _)| card.push(told));
        });
        self.issue_moved(id, again);
        true
    }

    pub(crate) fn begin_review(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let trees = trees_of(&card);
        if trees.is_empty() || card.text("worktree").is_empty() {
            return self.delivery.deliver(self, id, &summary(&card));
        }
        let programs = &self.programs_for(&card)?;
        if alone(&card) && self.recognised(programs, &card) {
            return self.delivery.publish(self, id);
        }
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
        if !gated(&card) && ahead == 0 {
            self.note(id, EMPTY);
            return Ok(());
        }
        self.store.change(id, |card| {
            card.say("column", "review");
            opens(card);
            fails(card, "");
            owe(card, READING, object(Vec::new()));
            if begins {
                issuing::due(card, Stage::Reviewed, None);
            }
        });
        if begins {
            self.issue_moved(id, gated(&card) || had(&card.0, "review"));
        }
        Ok(())
    }

    pub(crate) fn opens_pulls(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let now = print(&tasks::changes(&self.programs, &card));
        let works = matches!(card.text("state"), "running" | "waiting");
        if unopened(&card) && read(&card) && (works || now != told(&card, PRINT)) {
            self.store
                .changed((id, false), |card| owe(card, READING, object(Vec::new())));
            return Ok(());
        }
        let done = self.delivery.deliver(self, id, &built(&card));
        if done.as_ref().is_err_and(|why| why == MOVED) {
            self.store.changed((id, false), |card| {
                woken(card);
                owe(card, READING, object(Vec::new()));
            });
            return Ok(());
        }
        self.store.change(id, |card| match &done {
            Err(why) => {
                woken(card);
                tell(card, FAILED, &cut(why, WHY));
            }
            Ok(()) => fails(card, if reviews(card) { UNOPENED } else { "" }),
        });
        done
    }

    pub(crate) fn opening(&self, id: &str, claim: Option<String>) {
        let Some(which) = claim else {
            return;
        };
        self.store.put(id);
        self.background(id, move |flow, id| {
            if flow
                .card(id)
                .is_ok_and(|card| publishable(&card) || read(&card))
            {
                let _ = flow.opens_pulls(id);
            }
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

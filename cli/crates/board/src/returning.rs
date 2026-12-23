use crate::card::{Card, spoken};
use crate::flow::Flow;
use crate::git;
use crate::lanes::BUILD;
use crate::opinion::print;
use crate::resuming::building;
use crate::returning::branching::{Left, renewed, restored};
use crate::tasks::{self, home_of, path_of, trees_of};
use crate::value::{figure, holds, object, set, string, text, whole, within};
use json::Value;
use std::path::Path;

const MARK: &str = "returned";
const FORMER: &str = "former";
const ROUND: &str = "round";
const NEWS: &str = "news";
const DONE: &str = "done";
const REVIEW: &str = "review";
const COUNTS: [&str; 3] = ["added", "removed", LAP];
const TREE: [&str; 4] = ["branch", "base", "pull", ROUND];
pub const LAP: &str = "lap";

fn field(value: &Value, name: &str) -> Value {
    value.get(name).cloned().unwrap_or(Value::Null)
}

fn pull(tree: &Value) -> Option<&Value> {
    tree.get("pull").filter(|pull| **pull != Value::Null)
}

fn former(tree: &Value) -> Option<&Value> {
    tree.get(FORMER).filter(|former| holds(Some(former)))
}

pub fn merged(tree: &Value) -> bool {
    pull(tree).is_some_and(|pull| text(pull, "state") == "MERGED")
}

pub fn returned(card: &Card) -> bool {
    holds(card.0.get(MARK))
}

fn stale(tree: &Value) -> bool {
    merged(tree) || !path_of(tree).exists()
}

fn placed(card: &mut Card, trees: Vec<Value>) {
    for name in ["branch", "base"] {
        let first = trees.first().map_or("", |tree| text(tree, name));
        card.say(name, first);
    }
    let first = trees.iter().find_map(pull).cloned();
    card.set("pull", first.unwrap_or(Value::Null));
    card.set("trees", Value::Array(trees));
}

fn named(tree: &Value) -> String {
    let home = home_of(tree);
    match (text(tree, "name"), home.file_name()) {
        ("", Some(name)) => name.to_string_lossy().into_owned(),
        (name, _) => name.to_string(),
    }
}

pub fn informed(card: &Card, words: String) -> String {
    match card.0.get(MARK).is_some_and(|mark| holds(mark.get(NEWS))) {
        true => format!("{}\n\n{words}", prompts::news(card)),
        false => words,
    }
}

fn mark(card: &mut Card, (from, now, fresh): (&str, &str, bool)) {
    let mut mark = field(&card.0, MARK);
    if mark == Value::Null {
        mark = object(vec![("from", string(from))]);
        for name in COUNTS {
            set(&mut mark, name, field(&card.0, name));
        }
    }
    let fresh = fresh || holds(mark.get(NEWS));
    set(&mut mark, "print", string(now));
    set(&mut mark, NEWS, Value::Bool(fresh));
    card.set(MARK, mark);
}

fn left<'a>(tree: &'a Value, (repo, at): (&'a Path, &'a Path)) -> Left<'a> {
    let round = whole(tree, ROUND).map_or(1, |round| round.max(1) as u64);
    let branch = text(tree, "branch");
    let stem = branch.strip_suffix(&format!("-{round}"));
    Left {
        repo,
        at,
        stem: stem.filter(|_| round > 1).unwrap_or(branch),
        round,
        head: pull(tree).map_or("", |pull| text(pull, "head")),
    }
}

impl Flow {
    fn printed(&self, tree: &Value) -> String {
        let shown = (text(tree, "base"), "");
        print(&git::changes(&self.programs, &path_of(tree), shown))
    }

    fn restarted(&self, card: &Card, tree: &Value) -> Result<Value, String> {
        let programs = &self.programs_for(card)?;
        let (repo, path) = (home_of(tree), path_of(tree));
        let mut next = tree.clone();
        if pull(tree).is_some() && !merged(tree) {
            restored(programs, (&repo, &path), text(tree, "branch"))?;
            return Ok(next);
        }
        let (made, round) = renewed(programs, &left(tree, (&repo, &path)))?;
        let mut before = former(tree).cloned().unwrap_or_else(|| {
            let kept = TREE.map(|name| (name, field(tree, name)));
            object(kept.to_vec())
        });
        set(&mut next, "branch", string(made.branch));
        set(&mut next, "base", string(made.base));
        set(&mut next, "pull", Value::Null);
        set(&mut next, ROUND, figure(round));
        let since = match returned(card) {
            true => print(""),
            false => self.printed(&next),
        };
        set(&mut before, "print", string(since));
        set(&mut next, FORMER, before);
        Ok(next)
    }

    fn reopened(&self, card: &mut Card) -> Result<Vec<Value>, String> {
        let mut trees = trees_of(card);
        let mut notes = Vec::new();
        for tree in trees.iter_mut().filter(|tree| stale(tree)) {
            *tree = self.restarted(card, tree)?;
            if former(tree).is_some() {
                let (branch, base) = (text(tree, "branch"), text(tree, "base"));
                let words = format!("Branch {branch} from {base} in {}", named(tree));
                notes.push(spoken("note", &words));
            }
        }
        placed(card, trees);
        self.signed(card);
        Ok(notes)
    }

    pub(crate) fn leaves(&self, id: &str) -> Result<(), String> {
        let mut card = self.card(id)?;
        let trees = trees_of(&card);
        let late = trees.iter().any(stale);
        let from = match card.text("column") {
            BUILD if !late => return Ok(()),
            BUILD if trees.iter().any(merged) => DONE.to_string(),
            BUILD => REVIEW.to_string(),
            column => column.to_string(),
        };
        if !building(&card) {
            return Ok(());
        }
        let notes = match late {
            true => self.reopened(&mut card)?,
            false => Vec::new(),
        };
        let now = match late && returned(&card) {
            true => print(""),
            false => print(&tasks::changes(&self.programs, &card)),
        };
        self.store.change(id, |held| {
            mark(held, (&from, &now, !notes.is_empty()));
            if late {
                placed(held, trees_of(&card));
            }
            if let Some(first) = notes.first() {
                held.say(LAP, text(first, "id"));
            }
            notes.into_iter().for_each(|note| held.push(note));
            held.say("column", BUILD);
        });
        Ok(())
    }

    pub(crate) fn heeded(&self, id: &str) {
        self.store.edit(id, |card| {
            let mark = within(&mut card.0, MARK).filter(|mark| **mark != Value::Null);
            if let Some(mark) = mark {
                set(mark, NEWS, Value::Bool(false));
            }
        });
    }
}

mod branching;
mod prompts;
mod settling;

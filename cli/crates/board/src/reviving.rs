use crate::card::{Card, spoken};
use crate::concluding::alone;
use crate::delivery::keep;
use crate::flow::Flow;
use crate::git;
use crate::opinion::{KEY, print};
use crate::reviewing::{GATE, clears};
use crate::reviving::branching::{Left, renewed, restored};
use crate::tasks::{home_of, path_of, trees_of};
use crate::value::{figure, holds, object, set, string, text, whole};
use json::Value;
use std::path::Path;

const REVIVED: &str = "revived";
const FORMER: &str = "former";
const ROUND: &str = "round";
const NEWS: &str = "news";
const KEPT: [&str; 5] = ["added", "removed", LAP, GATE, KEY];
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

pub fn renewing(card: &Card) -> bool {
    trees_of(card).iter().any(|tree| former(tree).is_some())
}

fn gone(tree: &Value) -> bool {
    !path_of(tree).exists()
}

fn placed(card: &mut Card, trees: &[Value]) {
    keep(card, trees);
    for name in ["branch", "base"] {
        let first = trees.first().map_or("", |tree| text(tree, name));
        card.say(name, first);
    }
    let first = trees.iter().find_map(pull).cloned();
    card.set("pull", first.unwrap_or(Value::Null));
}

fn named(tree: &Value) -> String {
    let home = home_of(tree);
    match (text(tree, "name"), home.file_name()) {
        ("", Some(name)) => name.to_string_lossy().into_owned(),
        (name, _) => name.to_string(),
    }
}

pub fn informed(card: &Card, words: String) -> String {
    match holds(card.0.get(NEWS)) {
        true => format!("{}\n\n{words}", prompts::news(card)),
        false => words,
    }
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

    fn remade(&self, card: &Card, tree: &Value) -> Result<(Value, Value), String> {
        let programs = &self.programs_for(card)?;
        let (repo, path) = (home_of(tree), path_of(tree));
        let mut next = tree.clone();
        if !merged(tree) {
            restored(programs, (&repo, &path), text(tree, "branch"))?;
            let told = format!(
                "Branch {} from {}, in a new folder",
                text(tree, "branch"),
                text(tree, "base")
            );
            return Ok((next, spoken("note", &told)));
        }
        let (made, round) = renewed(programs, &left(tree, (&repo, &path)))?;
        let told = format!(
            "Branch {} from {} in {}",
            made.branch,
            made.base,
            named(tree)
        );
        set(&mut next, "branch", string(made.branch));
        set(&mut next, "base", string(made.base));
        set(&mut next, "pull", Value::Null);
        set(&mut next, ROUND, figure(round));
        let mut before = object(TREE.map(|name| (name, field(tree, name))).to_vec());
        set(&mut before, "print", string(self.printed(&next)));
        set(&mut next, FORMER, before);
        Ok((next, spoken("note", &told)))
    }

    fn again(&self, id: &str, due: impl Fn(&Value) -> bool) -> Result<(), String> {
        let card = self.card(id)?;
        let ours = matches!(card.0.get("trees"), Some(Value::Array(_)));
        let mut trees = trees_of(&card);
        if !ours || !trees.iter().any(&due) {
            return Ok(());
        }
        let known = renewing(&card);
        let (mut notes, mut lap) = (Vec::new(), String::new());
        for tree in trees.iter_mut().filter(|tree| due(tree)) {
            let (next, note) = self.remade(&card, tree)?;
            if merged(tree) && lap.is_empty() {
                lap = text(&note, "id").to_string();
            }
            *tree = next;
            notes.push(note);
        }
        self.store.edit(id, |card| {
            if !lap.is_empty() {
                if !known {
                    let kept = KEPT.map(|name| (name, field(&card.0, name)));
                    card.set(FORMER, object(kept.to_vec()));
                }
                card.set(NEWS, Value::Bool(true));
                card.say(LAP, &lap);
            }
            placed(card, &trees);
            if !trees.iter().any(|tree| pull(tree).is_some()) {
                clears(card);
                card.set(REVIVED, Value::Bool(true));
            }
        });
        self.signed(&self.card(id)?);
        self.store.change(id, |card| {
            notes.into_iter().for_each(|note| card.push(note))
        });
        Ok(())
    }

    pub(crate) fn revived(&self, id: &str) -> Result<(), String> {
        self.again(id, gone)
    }

    pub(crate) fn renews(&self, id: &str) -> Result<(), String> {
        self.again(id, merged)
    }

    pub(crate) fn heeded(&self, id: &str) {
        self.store.edit(id, |card| {
            if holds(card.0.get(NEWS)) {
                card.set(NEWS, Value::Null);
            }
        });
    }

    pub(crate) fn regrown(&self, card: &Card) -> bool {
        let again = holds(card.0.get(REVIVED)) && card.is("column", "done") && alone(card);
        let Some(programs) = again.then(|| self.programs_for(card).ok()).flatten() else {
            return false;
        };
        let grew = trees_of(card).iter().any(|tree| {
            let path = path_of(tree);
            git::dirty(&programs, &path) || git::ahead(&programs, &path, text(tree, "base")) > 0
        });
        if grew {
            self.store.edit(card.id(), outgrown);
        }
        grew
    }
}

pub fn outgrown(card: &mut Card) {
    card.set(REVIVED, Value::Null);
}

mod branching;
mod prompts;
mod settling;

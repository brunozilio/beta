use crate::apart::unfiltered;
use crate::card::Card;
use crate::concluding::alone;
use crate::delivery::keep;
use crate::flow::Flow;
use crate::git::{self, git, integration};
use crate::machine::Programs;
use crate::reviewing::GATE;
use crate::store::private_folder;
use crate::tasks::{home_of, path_of, trees_of};
use crate::value::{holds, set, string, text};
use json::Value;
use std::path::Path;

const REVIVED: &str = "revived";

fn merged(tree: &Value) -> bool {
    let pull = tree.get("pull");
    pull.is_some_and(|pull| text(pull, "state") == "MERGED")
}

fn next(programs: &Programs, repo: &Path, branch: &str) -> String {
    let taken = |name: &String| {
        ["refs/heads", "refs/remotes/origin"].iter().any(|under| {
            let named = format!("{under}/{name}");
            let asked = ["git", "rev-parse", "--verify", "--quiet", &named];
            programs.run(&asked, repo).ok
        })
    };
    let mut at = 2;
    loop {
        let name = format!("{branch}-{at}");
        if !taken(&name) {
            return name;
        }
        at += 1;
    }
}

fn remade(programs: &Programs, tree: &mut Value) -> Result<(), String> {
    let (repo, path) = (home_of(tree), text(tree, "path").to_string());
    let branch = text(tree, "branch").to_string();
    programs.run(&["git", "fetch", "--quiet", "origin"], &repo);
    let unfiltered = unfiltered(programs, &repo);
    if !merged(tree) {
        let again = ["worktree", "add", "--force", &path, &branch];
        return git(&unfiltered, &repo, &again).map(|_| ());
    }
    let base = integration(programs, &repo);
    let fresh = next(programs, &repo, &branch);
    let made = ["worktree", "add", "--force", "-b", &fresh, &path, &base];
    git(&unfiltered, &repo, &made)?;
    set(tree, "branch", string(fresh));
    set(tree, "base", string(base));
    set(tree, "pull", Value::Null);
    Ok(())
}

fn first(trees: &[Value], name: &str) -> Value {
    let value = trees.first().and_then(|tree| tree.get(name));
    value.cloned().unwrap_or(Value::Null)
}

impl Flow {
    pub(crate) fn revived(&self, card: &Card) -> Result<(), String> {
        let mut trees = trees_of(card);
        let gone = |tree: &Value| !path_of(tree).exists();
        let ours = matches!(card.0.get("trees"), Some(Value::Array(_)));
        if !ours || !trees.iter().any(gone) {
            return Ok(());
        }
        private_folder(card.text("worktree").as_ref())?;
        let programs = self.programs_for(card)?;
        for tree in trees.iter_mut().filter(|tree| gone(tree)) {
            remade(&programs, tree)?;
        }
        let mut pulls = trees.iter().filter_map(|tree| tree.get("pull"));
        let pull = pulls.find(|pull| **pull != Value::Null).cloned();
        self.store.edit(card.id(), |card| {
            keep(card, &trees);
            card.set("branch", first(&trees, "branch"));
            card.set("base", first(&trees, "base"));
            if pull.is_none() {
                card.set(GATE, Value::Null);
                card.set(REVIVED, Value::Bool(true));
            }
            card.set("pull", pull.unwrap_or(Value::Null));
        });
        let card = self.card(card.id())?;
        self.signed(&card);
        let told = format!(
            "Branch {} from {}, in a new folder",
            card.text("branch"),
            card.text("base")
        );
        self.note(card.id(), &told);
        Ok(())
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

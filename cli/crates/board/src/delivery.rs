use crate::card::Card;
use crate::deploys;
use crate::flow::{FINISHED, Flow};
use crate::following::{Following, followed};
use crate::git;
use crate::github;
use crate::guarding::busy;
use crate::jira::Tracker;
use crate::machine::now;
use crate::prompts::describing;
use crate::pulls;
use crate::settings::{Settings, load};
use crate::syncing;
use crate::tasks::{self, home_of, path_of, trees_of};
use crate::titles;
use crate::trouble::{noticed, open};
use crate::value::{figure, said, set, string, text};
use json::Value;
use std::path::PathBuf;

const UNRESOLVED: &str =
    "The merge still has conflicts, so nothing was pushed; ask the agent to finish it";
const REVIEWED: [&str; 4] = ["In Review", "Code Review", "Em revisão", "Review"];

pub struct Delivery {
    pub tracker: Tracker,
    pub home: PathBuf,
    pub following: Following,
}

fn pull(tree: &Value) -> Option<&Value> {
    tree.get("pull").filter(|pull| **pull != Value::Null)
}

fn keep(card: &mut Card, trees: &[Value]) {
    if matches!(card.0.get("trees"), Some(Value::Array(_))) {
        card.set("trees", Value::Array(trees.to_vec()));
    }
}

fn seen_in(card: &mut Card, looked: &[Value]) {
    let mut trees = trees_of(card);
    for tree in &mut trees {
        let same = |each: &&Value| text(each, "path") == text(tree, "path");
        if let Some(seen) = looked.iter().find(same).and_then(pull).cloned() {
            set(tree, "pull", seen);
        }
    }
    let first = trees.iter().find_map(pull).cloned();
    keep(card, &trees);
    if let Some(first) = first {
        card.set("pull", first);
    }
}

fn pushed(tree: &mut Value, mut seen: Value, head: &str) {
    if text(&seen, "head") != head {
        set(&mut seen, "checks", string(""));
        set(&mut seen, "checkList", Value::Array(Vec::new()));
    }
    set(&mut seen, "mergeable", string("UNKNOWN"));
    set(tree, "pull", seen);
}

impl Delivery {
    pub fn settings(&self, flow: &Flow) -> Settings {
        load(&flow.programs, &self.home, &flow.data)
    }

    pub fn track(&self, flow: &Flow, id: &str, (names, words): (&[&str], Option<&str>)) {
        let Ok(card) = flow.card(id) else {
            return;
        };
        if !card.is("source", "jira") {
            return;
        }
        let jira = match flow.issues_for(&card) {
            Ok(Some(jira)) => jira,
            Ok(None) => return,
            Err(why) => return flow.note(id, &why),
        };
        let key = card.text("key");
        let said = words.map_or(Ok(()), |words| self.tracker.comment(&jira, key, words));
        let moved = said.and_then(|()| self.tracker.transition(&jira, key, names));
        match moved {
            Ok(Some(status)) => {
                flow.did(id, "issue move", &[("issue", key), ("status", &status)]);
                flow.store
                    .change(id, |card| card.say("jiraStatus", &status));
            }
            Ok(None) => {}
            Err(why) => flow.note(id, &why),
        }
    }

    pub fn measure(&self, flow: &Flow, id: &str) -> Result<(), String> {
        let card = flow.card(id)?;
        if card.text("worktree").is_empty() || card.text("base").is_empty() {
            return Ok(());
        }
        let (added, removed) = git::counted(&tasks::changes(&flow.programs, &card));
        flow.store.changed((id, false), |card| {
            card.set("added", figure(added));
            card.set("removed", figure(removed));
        });
        Ok(())
    }

    fn opened(
        &self,
        flow: &Flow,
        card: &Card,
        (tree, summary): (&Value, &str),
    ) -> Result<Option<Value>, String> {
        let programs = &flow.programs_for(card)?;
        let path = path_of(tree);
        let (title, base) = (titles::told(card), text(tree, "base"));
        if git::dirty(programs, &path) {
            git::commit_all(programs, &path, &titles::subject(&title))?;
        }
        if git::ahead(programs, &path, base) == 0 {
            return Ok(None);
        }
        let branch = text(tree, "branch");
        git::push(programs, &path, branch)?;
        let title = match (card.text("key"), card.text("source")) {
            (key, "jira") if !key.is_empty() => format!("{key}: {title}"),
            _ => title,
        };
        let body = describing(card, summary);
        github::create(programs, (&home_of(tree), base, branch), (&title, &body)).map(Some)
    }

    pub fn deliver(&self, flow: &Flow, id: &str, summary: &str) -> Result<(), String> {
        let card = flow.card(id)?;
        if card.text("worktree").is_empty() {
            return Err("this task has no worktree yet; start it first".to_string());
        }
        let mut trees = trees_of(&card);
        if trees.is_empty() {
            flow.store.edit(id, |card| card.say("column", "review"));
            flow.note(id, "Finished. With no repository there is no pull request: check the result and move it to Done");
            return Ok(());
        }
        let mut opened = Vec::new();
        let opener = flow.opener(&card);
        let mut before = false;
        for at in 0..trees.len() {
            if pull(&trees[at]).is_some() {
                before = true;
                continue;
            }
            let Some(made) = self.opened(flow, &card, (&trees[at], summary))? else {
                continue;
            };
            opened.push(text(&made, "url").to_string());
            flow.did(id, "pull request open", &[("pull", text(&made, "url"))]);
            let told = pulls::opened(&made, &trees[at]);
            set(&mut trees[at], "pull", made.clone());
            flow.store.change(id, |card| {
                keep(card, &trees);
                card.opened_by(opener.clone());
                if card.0.get("pull").is_none_or(|pull| *pull == Value::Null) {
                    card.set("pull", made);
                }
                card.push(told);
            });
        }
        if opened.is_empty() && !before {
            flow.note(
                id,
                "No commits on the branch, so no pull request was opened",
            );
            return Ok(());
        }
        flow.store.change(id, |card| {
            noticed(card);
            card.say("column", "review");
        });
        self.following.soon(id);
        let words = format!("Pull request opened by the agent: {}", opened.join(" "));
        let words = (!opened.is_empty()).then_some(words.as_str());
        self.track(flow, id, (&REVIEWED, words));
        Ok(())
    }

    pub fn publish(&self, flow: &Flow, id: &str) -> Result<(), String> {
        let card = flow.card(id)?;
        let programs = &flow.programs_for(&card)?;
        let mut trees = trees_of(&card);
        let mut learned = Vec::new();
        for tree in trees.iter_mut().filter(|tree| pull(tree).is_some()) {
            let path = path_of(tree);
            if syncing::unresolved(programs, &path) {
                flow.note(id, UNRESOLVED);
                return Ok(());
            }
            if git::dirty(programs, &path) {
                let subject = "fix: address review feedback";
                git::commit_all(programs, &path, subject)?;
            }
            let branch = text(tree, "branch").to_string();
            git::push(programs, &path, &branch)?;
            flow.did(id, "pull request push", &[("branch", &branch)]);
            if let Some(seen) = github::view(programs, &home_of(tree), &branch) {
                let known = pull(tree).cloned().unwrap_or(Value::Null);
                learned.extend(pulls::learned(&known, &seen, tree));
                let head = syncing::head(programs, &path);
                match open(&seen) && head != text(&known, "head") {
                    true => pushed(tree, seen, &head),
                    false => set(tree, "pull", seen),
                }
            }
        }
        let first = trees.iter().find_map(pull).cloned();
        flow.store.change(id, |card| {
            keep(card, &trees);
            if let Some(first) = first {
                card.set("pull", first);
            }
            learned.into_iter().for_each(|each| card.push(each));
            noticed(card);
        });
        self.following.soon(id);
        Ok(())
    }

    pub fn refresh(&self, flow: &Flow) {
        for card in flow.store.all() {
            if followed(&card) {
                self.looked(flow, &card);
            }
            if deploys::watching(&card) {
                deploys::watch(flow, &card);
            }
        }
    }

    pub(crate) fn looked(&self, flow: &Flow, card: &Card) {
        let id = card.id();
        let Ok(programs) = flow.programs_for(card) else {
            return;
        };
        let mut trees = trees_of(card);
        let (mut changed, mut read) = (false, true);
        let mut learned = Vec::new();
        let mut shipped = Vec::new();
        for tree in &mut trees {
            let Some(known) = pull(tree).filter(|pull| open(pull)).cloned() else {
                continue;
            };
            let number = said(known.get("number"));
            let Some(seen) = github::view(&programs, &home_of(tree), &number) else {
                read = false;
                continue;
            };
            changed = changed || seen != known;
            if text(&seen, "state") == "MERGED" && text(&known, "state") != "MERGED" {
                flow.did(id, "pull request merged", &[("pull", text(&seen, "url"))]);
                shipped.extend(deploys::target(&seen, tree, now()));
            }
            learned.extend(pulls::learned(&known, &seen, tree));
            set(tree, "pull", seen);
        }
        let pulls: Vec<&Value> = trees.iter().filter_map(pull).collect();
        let merged = |pull: &&Value| text(pull, "state") == "MERGED";
        let merged = !pulls.is_empty() && pulls.iter().all(merged);
        let rests = |card: &Card| merged && busy(card).is_none();
        let over = flow.card(id).is_ok_and(|card| rests(&card));
        if !over && !changed {
            return self.following.looked(card, read);
        }
        let touched = over || !learned.is_empty();
        let now = flow.store.changed((id, touched), |card| {
            let over = rests(card);
            seen_in(card, &trees);
            noticed(card);
            if over {
                card.say("column", "done");
            }
            learned.into_iter().for_each(|each| card.push(each));
            deploys::start(card, shipped);
            (over, card.clone())
        });
        let over = now.as_ref().is_some_and(|(over, _)| *over);
        let seen = now.map_or_else(|| card.clone(), |(_, seen)| seen);
        self.following.looked(&seen, read);
        if over {
            self.track(flow, id, (&FINISHED, None));
            flow.runner.close(id);
            tasks::drop_trees(&flow.programs, card);
        }
    }
}

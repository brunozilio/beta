use crate::card::{Card, mode_for};
use crate::flow::{FINISHED, Flow};
use crate::git;
use crate::github;
use crate::jira::Tracker;
use crate::owners::Owner;
use crate::people::Person;
use crate::prompts::describing;
use crate::settings::{Settings, load};
use crate::tasks::{self, path_of, trees_of};
use crate::value::{cut, figure, said, set, string, text};
use json::Value;
use std::path::PathBuf;

const REVIEWED: [&str; 4] = ["In Review", "Code Review", "Em revisão", "Review"];

pub struct Delivery {
    pub tracker: Tracker,
    pub home: PathBuf,
}

fn pull(tree: &Value) -> Option<&Value> {
    tree.get("pull").filter(|pull| **pull != Value::Null)
}

fn opened_in(number: &str, tree: &Value) -> String {
    match text(tree, "name") {
        "" => format!("Pull request #{number} opened"),
        name => format!("Pull request #{number} opened in {name}"),
    }
}

fn merged_in(number: &str, tree: &Value) -> String {
    match text(tree, "name") {
        "" => format!("Pull request #{number} merged"),
        name => format!("Pull request #{number} merged in {name}"),
    }
}

fn keep(card: &mut Card, trees: &[Value]) {
    if matches!(card.0.get("trees"), Some(Value::Array(_))) {
        card.set("trees", Value::Array(trees.to_vec()));
    }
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
        let (title, base) = (card.text("title"), text(tree, "base"));
        if git::dirty(programs, &path) {
            let subject = cut(&title.to_lowercase(), 60);
            git::commit_all(programs, &path, &format!("feat: {subject}"))?;
        }
        if git::ahead(programs, &path, base) == 0 {
            return Ok(None);
        }
        git::push(programs, &path, text(tree, "branch"))?;
        let title = match (card.text("key"), card.text("source")) {
            (key, "jira") if !key.is_empty() => format!("{key}: {title}"),
            _ => title.to_string(),
        };
        let body = describing(card, summary);
        github::create(programs, (&path, base), (&title, &body)).map(Some)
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
        for at in 0..trees.len() {
            let Some(made) = self.opened(flow, &card, (&trees[at], summary))? else {
                continue;
            };
            opened.push(text(&made, "url").to_string());
            let number = said(made.get("number"));
            flow.did(id, "pull request open", &[("pull", text(&made, "url"))]);
            let told = opened_in(&number, &trees[at]);
            set(&mut trees[at], "pull", made.clone());
            flow.store.edit(id, |card| {
                keep(card, &trees);
                if card.0.get("pull").is_none_or(|pull| *pull == Value::Null) {
                    card.set("pull", made);
                }
            });
            flow.note(id, &told);
        }
        if opened.is_empty() {
            flow.note(
                id,
                "No commits on the branch, so no pull request was opened",
            );
            return Ok(());
        }
        flow.store.change(id, |card| card.say("column", "review"));
        let words = format!("Pull request opened by the agent: {}", opened.join(" "));
        self.track(flow, id, (&REVIEWED, Some(&words)));
        Ok(())
    }

    pub fn publish(&self, flow: &Flow, id: &str) -> Result<(), String> {
        let card = flow.card(id)?;
        let programs = &flow.programs_for(&card)?;
        let mut trees = trees_of(&card);
        for tree in trees.iter_mut().filter(|tree| pull(tree).is_some()) {
            let path = path_of(tree);
            if git::dirty(programs, &path) {
                let subject = "fix: address review feedback";
                git::commit_all(programs, &path, subject)?;
            }
            let branch = text(tree, "branch").to_string();
            git::push(programs, &path, &branch)?;
            flow.did(id, "pull request push", &[("branch", &branch)]);
            if let Some(seen) = github::view(programs, &path, None) {
                set(tree, "pull", seen);
            }
        }
        let first = trees.iter().find_map(pull).cloned();
        flow.store.change(id, |card| {
            keep(card, &trees);
            if let Some(first) = first {
                card.set("pull", first);
            }
        });
        Ok(())
    }

    pub fn refresh(&self, flow: &Flow) {
        for card in flow.store.all() {
            let open = card.0.get("pull").is_some_and(|pull| *pull != Value::Null);
            if open && !card.is("column", "done") && !card.text("worktree").is_empty() {
                self.looked(flow, &card);
            }
        }
    }

    fn looked(&self, flow: &Flow, card: &Card) {
        let id = card.id();
        let Ok(programs) = flow.programs_for(card) else {
            return;
        };
        let mut trees = trees_of(card);
        let mut changed = false;
        for tree in &mut trees {
            let Some(known) = pull(tree).cloned() else {
                continue;
            };
            let number = said(known.get("number"));
            let Some(seen) = github::view(&programs, &path_of(tree), Some(&number)) else {
                continue;
            };
            changed = changed || seen != known;
            if text(&seen, "state") == "MERGED" && text(&known, "state") != "MERGED" {
                flow.did(id, "pull request merged", &[("pull", text(&seen, "url"))]);
                flow.note(id, &merged_in(&number, tree));
            }
            set(tree, "pull", seen);
        }
        let pulls: Vec<&Value> = trees.iter().filter_map(pull).collect();
        let merged = |pull: &&Value| text(pull, "state") == "MERGED";
        let over = !pulls.is_empty() && pulls.iter().all(merged);
        if !over && !changed {
            return;
        }
        let first = pulls.first().map(|pull| (*pull).clone());
        flow.store.change(id, |card| {
            keep(card, &trees);
            if let Some(first) = first {
                card.set("pull", first);
            }
            if over {
                card.say("column", "done");
            }
        });
        if over {
            self.track(flow, id, (&FINISHED, None));
            flow.runner.close(id);
            tasks::drop_trees(&flow.programs, card);
        }
    }

    pub fn sync(&self, flow: &Flow, person: &Person) -> Result<u64, String> {
        let (jira, own) = flow.issues_of(&Owner::from(person))?;
        let jira = jira.ok_or("no issue tracker connected; add one with /tools")?;
        let jql = self.settings(flow).jql;
        let projects = flow.projects.all();
        let space = |key: &str| {
            let space = key.split('-').next().unwrap_or("");
            let named = projects
                .iter()
                .find(|project| project.text("jira") == space && !space.is_empty());
            named.map_or("", |project| project.text("id"))
        };
        let mut added = 0;
        for issue in self.tracker.search(&jira, &jql)? {
            let project = space(&issue.key);
            let cards = flow.store.all();
            let known = cards.iter().find(|card| issue.known(card, (person, own)));
            if let Some(known) = known {
                flow.store.changed((known.id(), false), |card| {
                    issue.refresh(card, project);
                });
                continue;
            }
            added += 1;
            let mut card = Card::blank(&flow.random.uuid(), issue.fields(project));
            card.set("mode", string(mode_for("backlog")));
            if own {
                card.say("account", &person.id);
                person.takes(&mut card);
            }
            flow.store.add(card, false);
        }
        Ok(added)
    }
}

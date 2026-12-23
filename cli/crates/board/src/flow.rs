use crate::acts::Noted;
use crate::agents::CARRIED;
use crate::card::{Card, item, mode_for, spoken};
use crate::concluding::reviews;
use crate::delivery::Delivery;
use crate::due::Errands;
use crate::issuing::{self, Stage};
use crate::lanes::Lanes;
use crate::machine::{Programs, now};
use crate::making::made;
use crate::opinion::Readers;
use crate::people::Person;
use crate::projects::{Projects, kept};
use crate::rework;
use crate::roster::Roster;
use crate::runner::{Ended, Runner, commanded};
use crate::showing::MEMORY;
use crate::starting;
use crate::store::Store;
use crate::tasks;
use crate::value::{figure, object, set, string};
use access::People;
use json::Value;
use sdk::ports::Random;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub struct Flow {
    pub store: Store,
    pub runner: Arc<Runner>,
    pub projects: Arc<Projects>,
    pub delivery: Arc<Delivery>,
    pub programs: Programs,
    pub random: Arc<dyn Random>,
    pub data: PathBuf,
    pub noted: Noted,
    pub roster: Arc<Roster>,
    pub readers: Arc<Readers>,
    pub errands: Arc<Errands>,
    pub lanes: Arc<Lanes>,
    pub people: Arc<dyn People>,
}

impl Flow {
    pub fn card(&self, id: &str) -> Result<Card, String> {
        self.store.get(id).ok_or_else(|| "no such task".to_string())
    }

    pub fn did(&self, id: &str, did: &str, fields: &[(&str, &str)]) {
        let mut all = vec![("task", id)];
        all.extend_from_slice(fields);
        (self.noted)(&Person::server(), did, &all);
    }

    pub fn note(&self, id: &str, words: &str) {
        self.store
            .change(id, |card| card.push(spoken("note", words)));
    }

    pub(crate) fn fail(&self, id: &str, why: &str) {
        self.store.change(id, |card| {
            starting::begun(card);
            card.say("state", "failed");
            card.push(spoken("error", why));
        });
    }

    pub(crate) fn prepare(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if !card.text("worktree").is_empty() {
            return self.revived(&card);
        }
        let project = self.projects.of(&card);
        if project.is_none() && !card.text("project").is_empty() {
            return Err("this task's project was deleted; create the task again".to_string());
        }
        let repos = project.as_ref().map(|project| project.repositories());
        if let Some(project) = project
            .as_ref()
            .filter(|_| repos.as_ref().is_some_and(Vec::is_empty))
        {
            return Err(format!(
                "{} has no git repository yet: add a folder that holds one in Projects",
                project.text("name")
            ));
        }
        let repos = repos.unwrap_or_default();
        let opened = tasks::open(&self.programs_for(&card)?, &card, (&repos, &self.data))?;
        self.store.edit(id, |card| {
            for (name, value) in opened {
                card.set(name, value);
            }
        });
        let card = self.card(id)?;
        self.signed(&card);
        let names: Vec<&str> = repos.iter().map(|repo| repo.name.as_str()).collect();
        let told = match names.is_empty() {
            true => "Working in a folder of its own, with no repository".to_string(),
            false => format!(
                "Branch {} from {} in {}",
                card.text("branch"),
                card.text("base"),
                names.join(", ")
            ),
        };
        self.note(id, &told);
        Ok(())
    }

    fn remember(&self, id: &str, facts: &[String]) -> Result<(), String> {
        let card = self.card(id)?;
        let Some(mut project) = self.projects.of(&card).filter(|_| !facts.is_empty()) else {
            return Ok(());
        };
        let (context, added) = kept(project.text("context"), facts);
        if added.is_empty() {
            return Ok(());
        }
        set(&mut project.0, "context", string(context));
        let at = figure(now());
        set(&mut project.0, "updatedAt", at);
        let name = project.text("name").to_string();
        self.projects.put(project)?;
        self.did(id, "project memory", &[("project", card.text("project"))]);
        let told = format!("Saved to {name}'s memory: {}", added.join("; "));
        let facts = Value::Array(added.iter().map(string).collect());
        let memory = object(vec![("squad", string(name)), ("facts", facts)]);
        let fields = vec![("text", string(told)), (MEMORY, memory)];
        self.store
            .change(id, |card| card.push(item("note", fields)));
        Ok(())
    }

    pub fn tracked(&self, id: &str, stage: Stage) {
        self.store
            .changed((id, false), |card| issuing::due(card, stage, None));
        self.background(id, |flow, id| {
            flow.issue_moved(id, false);
            Ok(())
        });
    }

    pub fn move_to(&self, id: &str, column: &str) -> Result<(), String> {
        let before = self.card(id)?.text("column").to_string();
        let ships = column == "done" && before != "done";
        self.store.change(id, |card| {
            card.say("column", column);
            card.say("mode", mode_for(column));
            if ships {
                issuing::due(card, Stage::Finished, None);
            }
        });
        if before == "backlog" && column == "planning" && !self.runner.running(id) {
            self.start(id, (String::new(), true));
        }
        if column == "review" && before != column {
            self.background(id, |flow, id| {
                flow.awaits_review(id);
                Ok(())
            });
        }
        if matches!(column, "done" | "backlog") {
            self.runner.close(id);
            self.unread(id);
        }
        if ships {
            self.background(id, |flow, id| {
                flow.issue_moved(id, false);
                Ok(())
            });
        }
        Ok(())
    }

    pub(crate) fn finished(&self, id: &str, ended: &Ended) -> Result<(), String> {
        self.mapped(id, ended);
        self.shelved(id, ended);
        self.delivery.measure(self, id)?;
        let result = ended.folded.result.as_deref();
        self.noted_replies(id, &ended.folded.replies);
        let kept = self.remember(id, &ended.folded.facts);
        if ended.ok && self.resorted(id, ended) {
            return kept;
        }
        if ended.line == CARRIED || !commanded(&ended.line) {
            rework::worked(&self.store, id, ended.ok);
            if rework::cut_short(&self.store, id) {
                self.drained(id);
                return kept;
            }
        }
        if ended.ok && self.drained(id) {
            return kept;
        }
        let over = ended.ok || (commanded(&ended.line) && ended.line != CARRIED);
        let back = over && rework::ended(&self.store, &self.programs, id);
        if ended.line == CARRIED {
            return self.carried(id);
        }
        if !back && commanded(&ended.line) && result.is_none_or(str::is_empty) {
            return kept;
        }
        kept?;
        let card = self.card(id)?;
        if !(ended.ok || back) || matches!(card.text("state"), "running" | "waiting") {
            return Ok(());
        }
        if made(&card).is_some() {
            self.presented(&card);
            return Ok(());
        }
        if card.is("column", "planning") && !card.is("planState", "pending") {
            self.planned(&card, ended);
            return Ok(());
        }
        if card.0.get("pull").is_some_and(|pull| *pull != Value::Null) {
            self.delivery.publish(self, id)?;
            return match card.is("column", "working") {
                true => self.delivery.deliver(self, id, result.unwrap_or("")),
                false => Ok(()),
            };
        }
        let builds = card.is("column", "working") && card.is("planState", "accepted");
        if builds || reviews(&card) || self.regrown(&card) {
            return self.begin_review(id);
        }
        Ok(())
    }
}

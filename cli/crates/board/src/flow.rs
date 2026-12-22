use crate::acts::Noted;
use crate::agents::CARRIED;
use crate::card::{Card, item, mode_for, spoken};
use crate::delivery::Delivery;
use crate::due::Errands;
use crate::fixing::spoken_over;
use crate::images;
use crate::issuing::{self, Stage};
use crate::machine::{Programs, now};
use crate::opinion::Readers;
use crate::people::Person;
use crate::projects::{Projects, kept};
use crate::prompts::{LOOK, again, following, planning};
use crate::resuming::{building, standing};
use crate::roster::Roster;
use crate::runner::{Ended, Runner, commanded};
use crate::showing::MEMORY;
use crate::starting;
use crate::store::Store;
use crate::tasks;
use crate::undo::checkpointed;
use crate::value::{figure, object, set, string, text};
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

    fn prepare(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        if !card.text("worktree").is_empty() {
            return Ok(());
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

    pub fn start(&self, id: &str, (feedback, said): (String, bool)) {
        let words = match said && !feedback.is_empty() {
            true => again(&feedback),
            false => feedback.clone(),
        };
        self.store
            .change(id, |card| starting::begin(card, (&words, &[])));
        self.background(id, move |flow, id| {
            flow.prepare(id)?;
            flow.store.change(id, |card| {
                card.say("column", "planning");
                card.say("planState", "none");
                if !feedback.is_empty() && said {
                    card.push(spoken("user", &feedback));
                }
            });
            if feedback.is_empty() {
                flow.tracked(id, Stage::Started);
            }
            let card = flow.card(id)?;
            let project = flow.projects.of(&card);
            let plan = || planning(&card, project.as_ref());
            let prompt = match (feedback.is_empty(), card.text("session").is_empty()) {
                (true, _) => plan(),
                (false, false) if said => again(&feedback),
                (false, false) => feedback,
                (false, true) => format!(
                    "{}\n\nThe person asked for changes to the previous plan:\n{feedback}",
                    plan()
                ),
            };
            flow.turn(id, prompt, &[])
        });
    }

    pub fn tracked(&self, id: &str, stage: Stage) {
        self.store
            .changed((id, false), |card| issuing::due(card, stage, None));
        self.background(id, |flow, id| {
            flow.issue_moved(id, false);
            Ok(())
        });
    }

    pub fn say(&self, id: &str, (words, images): (&str, Vec<String>), effort: &str) {
        let mut said = spoken("user", words);
        let by = self.runner.person(id);
        if by != Person::server() {
            let who = vec![("id", string(&by.id)), ("name", string(&by.name))];
            set(&mut said, "by", object(who));
        }
        if !images.is_empty() {
            set(&mut said, "images", images::named(&images));
        }
        let item = text(&said, "id").to_string();
        let words = if words.is_empty() { LOOK } else { words };
        let given = self.store.change(id, |card| {
            card.push(said);
            let given = starting::joined(card, (words.to_string(), images.clone()));
            starting::begin(card, (&given.0, &given.1));
            spoken_over(card, words);
            card.say("effort", effort);
            given
        });
        let (words, images) = given.unwrap_or((words.to_string(), images));
        self.background(id, move |flow, id| {
            flow.prepare(id)?;
            let card = flow.card(id)?;
            let taken = tasks::snapshot(&flow.programs, &card, &flow.random.uuid());
            let commands = commanded(&words);
            flow.store.edit(id, |card| {
                if let Ok(taken) = taken {
                    checkpointed(card, &item, &taken);
                }
                if !commands && card.is("column", "backlog") {
                    card.say("column", "planning");
                }
            });
            if commands {
                return flow.turn(id, words, &images);
            }
            let card = flow.card(id)?;
            let words = flow.repaired(&card, words)?;
            let project = flow.projects.of(&card);
            let standing = match card.text("session").is_empty() && building(&card) {
                true => standing(&flow.programs, &card),
                false => String::new(),
            };
            let told = following(&card, (&words, &standing), project.as_ref());
            flow.turn(id, told, &images)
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

    fn carried(&self, id: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let pull = card.0.get("pull").is_some_and(|pull| *pull != Value::Null);
        match pull && card.is("state", "idle") {
            true => self.delivery.publish(self, id),
            false => Ok(()),
        }
    }

    pub(crate) fn finished(&self, id: &str, ended: &Ended) -> Result<(), String> {
        self.mapped(id, ended);
        self.delivery.measure(self, id)?;
        let result = ended.folded.result.as_deref();
        let kept = self.remember(id, &ended.folded.facts);
        if ended.ok && self.drained(id) {
            return kept;
        }
        if ended.line == CARRIED {
            return self.carried(id);
        }
        if commanded(&ended.line) && result.is_none_or(str::is_empty) {
            return kept;
        }
        kept?;
        let card = self.card(id)?;
        if !ended.ok || matches!(card.text("state"), "running" | "waiting") {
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
        if card.is("column", "working") && card.is("planState", "accepted") {
            return self.delivery.deliver(self, id, result.unwrap_or(""));
        }
        Ok(())
    }
}

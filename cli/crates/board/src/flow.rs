use crate::acts::Noted;
use crate::agents::CARRIED;
use crate::card::{Card, mode_for, spoken};
use crate::delivery::Delivery;
use crate::fixing::spoken_over;
use crate::images;
use crate::machine::{Programs, now};
use crate::opinion::Readers;
use crate::people::Person;
use crate::projects::{Projects, kept, remembered};
use crate::prompts::{LOOK, again, following, planning};
use crate::resuming::{building, standing};
use crate::roster::Roster;
use crate::runner::{Ended, Runner, commanded};
use crate::store::Store;
use crate::tasks;
use crate::undo::checkpointed;
use crate::value::{figure, object, set, string, text};
use access::People;
use json::Value;
use sdk::ports::Random;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

const STARTED: [&str; 3] = ["In Progress", "Em andamento", "Doing"];
pub const FINISHED: [&str; 3] = ["Done", "Concluído", "Closed"];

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
            card.say("state", "failed");
            card.push(spoken("error", why));
        });
    }

    pub(crate) fn background(
        &self,
        id: &str,
        work: impl FnOnce(&Flow, &str) -> Result<(), String> + Send + 'static,
    ) {
        let (flow, id) = (self.clone(), id.to_string());
        thread::spawn(move || {
            if let Err(why) = work(&flow, &id) {
                flow.fail(&id, &why);
            }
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

    fn remember(&self, id: &str, words: &str) -> Result<(), String> {
        let card = self.card(id)?;
        let facts = remembered(words);
        let Some(mut project) = self.projects.of(&card).filter(|_| !facts.is_empty()) else {
            return Ok(());
        };
        let (context, added) = kept(project.text("context"), &facts);
        if added.is_empty() {
            return Ok(());
        }
        set(&mut project.0, "context", string(context));
        let at = figure(now());
        set(&mut project.0, "updatedAt", at);
        let name = project.text("name").to_string();
        self.projects.put(project)?;
        self.did(id, "project memory", &[("project", card.text("project"))]);
        let added = added.join("; ");
        self.note(id, &format!("Saved to {name}'s memory: {added}"));
        Ok(())
    }

    pub fn start(&self, id: &str, (feedback, said): (String, bool)) {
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
                flow.tracked(id, &STARTED);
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

    pub fn tracked(&self, id: &str, names: &'static [&'static str]) {
        self.background(id, move |flow, id| {
            flow.delivery.track(flow, id, (names, None));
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
        self.store.change(id, |card| {
            card.push(said);
            spoken_over(card, words);
            card.say("effort", effort);
        });
        let words = match words {
            "" => LOOK.to_string(),
            words => words.to_string(),
        };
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
        self.store.change(id, |card| {
            card.say("column", column);
            card.say("mode", mode_for(column));
        });
        if before == "backlog" && column == "planning" && !self.runner.running(id) {
            self.start(id, (String::new(), true));
        }
        if matches!(column, "done" | "backlog") {
            self.runner.close(id);
        }
        if column == "done" && before != "done" {
            self.tracked(id, &FINISHED);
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
        if ended.ok && self.drained(id) {
            return self.remember(id, result.unwrap_or(""));
        }
        if ended.line == CARRIED {
            return self.carried(id);
        }
        if commanded(&ended.line) && result.is_none_or(str::is_empty) {
            return Ok(());
        }
        self.remember(id, result.unwrap_or(""))?;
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
            if card.is("column", "working") {
                self.store.change(id, |card| card.say("column", "review"));
            }
            return Ok(());
        }
        if card.is("column", "working") && card.is("planState", "accepted") {
            return self.delivery.deliver(self, id, result.unwrap_or(""));
        }
        Ok(())
    }
}

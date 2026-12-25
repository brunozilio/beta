use crate::accounts::variable;
use crate::assigning::{TYPE, answered_priority, answered_type};
use crate::card::Card;
use crate::due::summary;
use crate::flow::Flow;
use crate::leading::{Led, built};
use crate::owing::{TITLE, UNDERSTOOD, owe, step};
use crate::reading::{followed, started};
use crate::tally;
use crate::titles;
use crate::value::{cut, object, set, string, text};
use json::Value;
use std::process::Command;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

const NAME: &str = "title";
const RANK: &str = "priority";
const SEEN: usize = 4_000;
const REPOSITORIES: usize = 10;
const TAKEN: usize = 30;
const LONGEST: Duration = Duration::from_secs(60);

fn asked(card: &Card) -> String {
    let request = card.text("description");
    let whole = match titles::ours(card) {
        true => request.to_string(),
        false => format!("{}\n\n{request}", card.text("title")),
    };
    cut(whole.trim(), SEEN)
}

fn answered(card: &Card) -> String {
    let said = match card.text("plan") {
        "" => summary(card),
        plan => plan.to_string(),
    };
    cut(&said, SEEN)
}

fn owner(card: &Card) -> &str {
    card.0.get("owner").map_or("", |owner| text(owner, "id"))
}

fn listed(beside: &[Card], card: &Card) -> Value {
    let own = beside.iter().filter(|each| owner(each) == owner(card));
    let titles = own.map(|each| string(each.text("title"))).take(TAKEN);
    Value::Array(titles.collect())
}

fn free(beside: &[Card], title: &str) -> bool {
    let title = title.to_lowercase();
    let same = |each: &Card| each.text("title").to_lowercase() == title;
    !beside.iter().any(same)
}

impl Flow {
    fn beside(&self, card: &Card) -> Vec<Card> {
        let same = |each: &Card| each.id() != card.id() && each.is("project", card.text("project"));
        let all = self.store.all().into_iter();
        all.filter(same).collect()
    }

    pub(crate) fn helper(
        &self,
        (card, verb): (&Card, &str),
        said: Value,
    ) -> Result<(Command, String), String> {
        let led = Led::of(card, built(card));
        let program = self.runner.program().to_string_lossy();
        let mut command = self.programs.command(&program);
        command.arg(verb).current_dir(&self.data);
        if !led.model.is_empty() {
            command.args(["--model", &led.model]);
        }
        for setting in led.helping() {
            command.args(["--setting", setting]);
        }
        let lent = self.lent_for(card.id())?;
        command.envs(lent.map(|lent| (variable(), lent)));
        Ok((command, said.to_json()))
    }

    pub(crate) fn said(&self, card: &Card, agent: &str) -> Value {
        let project = self.projects.of(card);
        let name = project.as_ref().map_or("", |project| project.text("name"));
        let repos = project.as_ref().map(|project| project.repositories());
        let repos = repos.into_iter().flatten().take(REPOSITORIES);
        object(vec![
            ("person", string(asked(card))),
            ("agent", string(agent)),
            ("project", string(name)),
            (
                "repositories",
                Value::Array(repos.map(|repo| string(repo.name)).collect()),
            ),
        ])
    }

    pub(crate) fn once(
        &self,
        (command, request): (Command, String),
        (kind, longest): (&str, Duration),
    ) -> Result<Option<Value>, String> {
        let started = started(command)?;
        let _ = started.input.send(request);
        let pid = started.child.id();
        let (over, ended) = channel::<()>();
        let runner = self.runner.clone();
        let watching = thread::spawn(move || {
            if ended.recv_timeout(longest) == Err(RecvTimeoutError::Timeout) {
                runner.signal(pid);
            }
        });
        let mut result = None;
        followed(started, |event| {
            if text(event, "type") == kind {
                result = Some(event.clone());
            }
        });
        drop(over);
        let _ = watching.join();
        Ok(result)
    }

    pub(crate) fn helped<T>(
        &self,
        id: &str,
        (asking, longest): ((Command, String), Duration),
        keep: impl FnOnce(&mut Card, &Value) -> T,
    ) -> Option<T> {
        let result = self.once(asking, ("result", longest)).ok()??;
        self.store.changed((id, false), |card| {
            tally::kept(card, &result);
            keep(card, &result)
        })
    }

    fn renamed(&self, card: &Card, (agent, longest): (&str, Duration)) {
        let beside = self.beside(card);
        let mut said = self.said(card, agent);
        set(&mut said, "taken", listed(&beside, card));
        let Ok(asking) = self.helper((card, NAME), said) else {
            return;
        };
        let named = self.helped(card.id(), (asking, longest), |card, result| {
            let title = titles::made(text(result, "text"));
            let title = title.filter(|title| free(&beside, title));
            title.is_some_and(|title| match agent {
                "" => titles::renamed(card, &title),
                _ => titles::agreed(card, &title),
            })
        });
        if named == Some(true) {
            self.did(card.id(), "task title", &[]);
        }
    }

    fn ranked(&self, card: &Card, longest: Duration) {
        let said = object(vec![("person", string(asked(card)))]);
        let Ok(asking) = self.helper((card, RANK), said) else {
            return;
        };
        let ranked = self.helped(card.id(), (asking, longest), |card, result| {
            let priority = answered_priority(text(result, "priority"));
            let sort = answered_type(text(result, TYPE));
            (
                priority.filter(|_| card.suggested(priority)),
                sort.filter(|_| card.suggested_type(sort)),
            )
        });
        let (priority, sort) = ranked.unwrap_or_default();
        if let Some(priority) = priority {
            self.did(card.id(), "task priority", &[("priority", priority)]);
        }
        if let Some(sort) = sort {
            self.did(card.id(), "task type", &[(TYPE, sort)]);
        }
    }

    pub(crate) fn retitled(&self, id: &str) {
        if let Ok(card) = self.card(id)
            && card.is(titles::BY, titles::REQUEST)
        {
            self.renamed(&card, ("", LONGEST));
        }
        if let Ok(card) = self.card(id)
            && card.unclassified()
        {
            self.ranked(&card, LONGEST);
        }
        self.prioritized(id);
    }

    pub(crate) fn prioritized(&self, id: &str) {
        if self.card(id).is_ok_and(|card| card.unranked()) {
            self.store.changed((id, false), Card::usual);
        }
    }

    pub(crate) fn titled(&self, id: &str) {
        let errand = self.errands.begin(id);
        let which = self.owes(id, TITLE);
        let (flow, id) = (self.clone(), id.to_string());
        thread::spawn(move || {
            flow.retitled(&id);
            flow.repaid(&id, (TITLE, &which));
            drop(errand);
        });
    }

    pub(crate) fn agreed(&self, id: &str, which: &str) {
        if let Ok(card) = self.card(id)
            && titles::ours(&card)
        {
            self.renamed(&card, (&answered(&card), LONGEST));
        }
        self.repaid(id, (UNDERSTOOD, which));
    }

    pub(crate) fn understood(&self, id: &str) {
        let errand = self.errands.begin(id);
        let owed = self.store.changed((id, false), |card| {
            titles::understood(card).then(|| owe(card, UNDERSTOOD, object(Vec::new())))?;
            step(card, UNDERSTOOD)
        });
        let Some(owed) = owed.flatten() else {
            return;
        };
        let (flow, id) = (self.clone(), id.to_string());
        thread::spawn(move || {
            flow.agreed(&id, text(&owed, "id"));
            drop(errand);
        });
    }
}

#[cfg(test)]
mod tests;

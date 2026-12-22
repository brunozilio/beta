use crate::accounts::variable;
use crate::assigning::answered_priority;
use crate::card::Card;
use crate::flow::Flow;
use crate::owing::TITLE;
use crate::reading::{followed, started};
use crate::spawning::chosen;
use crate::tally;
use crate::titles;
use crate::value::{cut, text};
use json::Value;
use std::process::Command;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

const VERB: &str = "title";
const SEEN: usize = 4_000;
const LONGEST: Duration = Duration::from_secs(60);

fn asked(card: &Card) -> String {
    let request = card.text("description");
    match card.is(titles::BY, titles::REQUEST) {
        true => request.to_string(),
        false => format!("{}\n\n{request}", card.text("title"))
            .trim()
            .to_string(),
    }
}

pub fn wanted(card: &Card) -> bool {
    let unranked = card.text("priorityBy").is_empty() && !card.is("source", "jira");
    card.is(titles::BY, titles::REQUEST) || unranked
}

impl Flow {
    fn namer(&self, id: &str) -> Result<(Command, String), String> {
        let card = self.card(id)?;
        let model = match card.text("model") {
            "" => self.default_model(&card),
            model => model.to_string(),
        };
        let program = self.runner.program().to_string_lossy();
        let mut command = self.programs.command(&program);
        command.arg(VERB).current_dir(&self.data);
        if !model.is_empty() {
            command.args(["--model", &model]);
        }
        for setting in chosen(&card) {
            command.args(["--setting", &setting]);
        }
        let lent = self.lent_for(id)?;
        command.envs(lent.map(|lent| (variable(), lent)));
        Ok((command, cut(&asked(&card), SEEN)))
    }

    fn asked_title(&self, id: &str, longest: Duration) -> Result<Option<Value>, String> {
        self.once(self.namer(id)?, ("result", longest))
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

    pub(crate) fn retitled(&self, id: &str) {
        self.renamed(id, LONGEST);
    }

    fn renamed(&self, id: &str, longest: Duration) {
        let Ok(Some(result)) = self.asked_title(id, longest) else {
            return;
        };
        let title = titles::made(text(&result, "text"));
        let priority = answered_priority(text(&result, "priority"));
        let done = self.store.changed((id, false), |card| {
            tally::kept(card, &result);
            let named = title.is_some_and(|title| titles::renamed(card, &title));
            (named, card.suggested(priority))
        });
        let (named, suggested) = done.unwrap_or_default();
        if named {
            self.did(id, "task title", &[]);
        }
        if let Some(priority) = priority.filter(|_| suggested) {
            self.did(id, "task priority", &[("priority", priority)]);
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
}

#[cfg(test)]
mod tests;

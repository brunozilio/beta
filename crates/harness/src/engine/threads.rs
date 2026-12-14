use super::subagents::Began;
use super::{Engine, Inner, Part, Place, user};
use crate::codec::{object, string};
use crate::session::Assignment;
use json::Value;
use runtime::held;
use sdk::{Agent, Block, Front, Message, Show};

pub struct Thread {
    pub id: String,
    pub agent: String,
    pub label: String,
    pub messages: Vec<Message>,
    pub place: Place,
}

#[derive(Default)]
pub struct Threads {
    kept: Vec<Thread>,
    made: usize,
}

impl Threads {
    pub fn open(&mut self, agent: &str, label: &str) -> Thread {
        self.made += 1;
        Thread {
            id: format!("{agent}-{}", self.made),
            agent: agent.to_string(),
            label: label.to_string(),
            messages: Vec::new(),
            place: Place::default(),
        }
    }

    pub fn take(&mut self, id: &str) -> Option<Thread> {
        let at = self.kept.iter().position(|thread| thread.id == id)?;
        Some(self.kept.remove(at))
    }

    pub fn keep(&mut self, thread: Thread) {
        self.kept.push(thread);
    }

    pub fn listed(&self) -> Vec<sdk::hook::Thread> {
        let row = |thread: &Thread| sdk::hook::Thread {
            id: thread.id.clone(),
            agent: thread.agent.clone(),
            label: thread.label.clone(),
        };
        self.kept.iter().map(row).collect()
    }
}

impl Engine<'_> {
    pub(super) fn helper(&self, name: &str) -> Result<&dyn Agent, String> {
        let helpers = self.parts.helpers();
        let found = helpers.iter().find(|agent| agent.name() == name);
        found.copied().ok_or_else(|| {
            let known: Vec<&str> = helpers.iter().map(|agent| agent.name()).collect();
            format!(
                "there is no agent named {name}; use one of: {}",
                known.join(", ")
            )
        })
    }

    pub(super) fn talk(
        &self,
        front: &dyn Front,
        thread: Thread,
        text: &str,
        args: &Value,
    ) -> Result<String, String> {
        let id = thread.id.clone();
        let (done, thread) = self.ran(front, thread, text, args);
        let Some(thread) = thread else {
            return done;
        };
        held(self.threads).keep(thread);
        done.map(|said| {
            format!("{said}\n\n[agent {id}: SendMessage to {id} continues it with what it already knows]")
        })
    }

    pub(crate) fn alone(&self, front: &dyn Front, task: Assignment) -> Result<String, String> {
        let agent = self.helper(&task.agent)?;
        let thread = Thread {
            id: task.thread,
            agent: agent.name().to_string(),
            label: task.label,
            messages: task.history,
            place: Place {
                root: task.root,
                model: task.model,
                effort: task.effort,
                started_by: Vec::new(),
            },
        };
        let args = object(vec![("prompt", string(&task.prompt))]);
        self.ran(front, thread, &task.prompt, &args).0
    }

    fn ran(
        &self,
        front: &dyn Front,
        mut thread: Thread,
        text: &str,
        args: &Value,
    ) -> (Result<String, String>, Option<Thread>) {
        let started = self.helper(&thread.agent).and_then(|agent| {
            let began = self.starting(front, &mut thread, agent, (text, args))?;
            Ok((agent, began))
        });
        let (agent, text) = match started {
            Ok((agent, Began::Here(text))) => (agent, text),
            Ok((_, Began::Elsewhere(report))) => return (Ok(report), None),
            Err(problem) => return (Err(problem), Some(thread)),
        };
        let text = text.as_str();
        front.show(&Show::AgentStart {
            id: &thread.id,
            agent: &thread.agent,
            label: &thread.label,
            args,
        });
        let before = thread.messages.len();
        thread
            .messages
            .push(user(vec![Block::Text(text.to_string())]));
        let quiet = Inner::thread(front, &thread.id, &thread.label);
        let id = thread.id.as_str();
        let place = thread.place.clone();
        let done = self.invoked(id, (&thread.agent, text), || {
            self.work_in(
                agent,
                &quiet,
                &mut thread.messages,
                (Part::Helper, id),
                &place,
            )
        });
        let stopped = done.as_ref().is_ok_and(|outcome| outcome.cancelled);
        let done = done
            .map(|outcome| outcome.text)
            .map_err(|refusal| refusal.message);
        let done = self.stopping(front, &thread, (done, stopped), before);
        let (ok, said) = match &done {
            Ok(said) => (true, said.as_str()),
            Err(said) => (false, said.as_str()),
        };
        front.show(&Show::AgentDone {
            id: &thread.id,
            label: &thread.label,
            ok,
            text: said,
        });
        if done.is_err() {
            thread.messages.truncate(before);
        }
        (done, Some(thread))
    }
}

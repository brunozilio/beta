use super::{Engine, Inner, Part, user};
use crate::codec::{object, string};
use json::Value;
use runtime::held;
use sdk::{Agent, Block, Front, Message, Show};

pub struct Thread {
    pub id: String,
    pub agent: &'static str,
    pub label: String,
    pub messages: Vec<Message>,
}

#[derive(Default)]
pub struct Threads {
    kept: Vec<Thread>,
    made: usize,
}

impl Threads {
    pub fn open(&mut self, agent: &'static str, label: &str) -> Thread {
        self.made += 1;
        Thread {
            id: format!("{agent}-{}", self.made),
            agent,
            label: label.to_string(),
            messages: Vec::new(),
        }
    }

    pub fn take(&mut self, id: &str) -> Option<Thread> {
        let at = self.kept.iter().position(|thread| thread.id == id)?;
        Some(self.kept.remove(at))
    }

    pub fn keep(&mut self, thread: Thread) {
        self.kept.push(thread);
    }

    pub fn listed(&self) -> Vec<(String, &'static str, String)> {
        let row = |thread: &Thread| (thread.id.clone(), thread.agent, thread.label.clone());
        self.kept.iter().map(row).collect()
    }
}

impl Engine<'_> {
    pub(super) fn helper(&self, name: &str) -> Result<&dyn Agent, String> {
        let helpers = self.parts.helpers();
        let found = helpers.iter().find(|agent| agent.name() == name);
        found.map(|agent| agent.as_ref()).ok_or_else(|| {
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
        held(self.threads).keep(thread);
        done.map(|said| {
            format!("{said}\n\n[agent {id}: send_message to {id} continues it with what it already knows]")
        })
    }

    pub(crate) fn alone(
        &self,
        id: &str,
        agent: &str,
        label: &str,
        prompt: &str,
    ) -> Result<String, String> {
        let agent = self.helper(agent)?;
        let thread = Thread {
            id: id.to_string(),
            agent: agent.name(),
            label: label.to_string(),
            messages: Vec::new(),
        };
        let args = object(vec![("prompt", string(prompt))]);
        self.ran(self.host.front, thread, prompt, &args).0
    }

    fn ran(
        &self,
        front: &dyn Front,
        mut thread: Thread,
        text: &str,
        args: &Value,
    ) -> (Result<String, String>, Thread) {
        let agent = match self.helper(thread.agent) {
            Ok(agent) => agent,
            Err(problem) => return (Err(problem), thread),
        };
        front.show(&Show::AgentStart {
            id: &thread.id,
            agent: thread.agent,
            label: &thread.label,
            args,
        });
        let before = thread.messages.len();
        thread
            .messages
            .push(user(vec![Block::Text(text.to_string())]));
        let quiet = Inner::thread(front, &thread.id, &thread.label);
        let id = thread.id.as_str();
        let done = self.invoked(id, thread.agent, || {
            self.work(agent, &quiet, &mut thread.messages, Part::Helper, id)
        });
        let stopped = self.parts.prompts.stopped;
        let done = done
            .map(|outcome| reported(outcome, stopped))
            .map_err(|refusal| refusal.message);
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
        (done, thread)
    }
}

fn reported(outcome: runtime::Outcome, stopped: &str) -> String {
    if outcome.cancelled {
        format!("{stopped}{}", outcome.text)
    } else {
        outcome.text
    }
}

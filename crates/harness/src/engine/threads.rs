use super::subagents::Began;
use super::{Engine, Inner, Part, Place, user};
use crate::codec::{object, string};
use crate::dispatch::Started;
use crate::session::Assignment;
use json::Value;
use runtime::held;
use sdk::spend::Call;
use sdk::{Agent, Block, Front, Message, Show};

pub struct Thread {
    pub id: String,
    pub agent: String,
    pub label: String,
    pub messages: Vec<Message>,
    pub place: Place,
    pub kept: bool,
}

#[derive(Default)]
pub struct Threads {
    kept: Vec<Thread>,
    made: usize,
    counted: bool,
    seated: Vec<(String, String)>,
}

fn numbered(part: &str) -> Option<usize> {
    let (_, number) = part.rsplit_once('-')?;
    let digits = !number.is_empty() && number.chars().all(|each| each.is_ascii_digit());
    number.parse().ok().filter(|_| digits)
}

impl Threads {
    fn past(&mut self, calls: &[Call]) {
        if self.counted {
            return;
        }
        self.counted = true;
        let numbers = calls.iter().filter_map(|call| numbered(&call.part));
        self.made = numbers.fold(self.made, usize::max);
    }

    pub fn open(&mut self, agent: &str, label: &str) -> Thread {
        self.made = self.made.saturating_add(1);
        Thread {
            id: format!("{agent}-{}", self.made),
            agent: agent.to_string(),
            label: label.to_string(),
            messages: Vec::new(),
            place: Place::default(),
            kept: true,
        }
    }

    pub(super) fn sit(&mut self, who: &str, agent: &str) {
        self.seated.push((who.to_string(), agent.to_string()));
    }

    pub(super) fn rise(&mut self, who: &str) {
        if let Some(at) = self.seated.iter().rposition(|(each, _)| each == who) {
            self.seated.remove(at);
        }
    }

    pub(super) fn seated(&self, who: &str) -> Option<String> {
        let found = self.seated.iter().rev().find(|(each, _)| each == who);
        found.map(|(_, agent)| agent.clone())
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
    pub(super) fn open(&self, agent: &str, label: &str) -> Thread {
        let mut threads = held(self.threads);
        threads.past(held(self.spend).calls());
        threads.open(agent, label)
    }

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
        let (done, thread) = self.ran(front, thread, text, args);
        if let Some(thread) = thread {
            held(self.threads).keep(thread);
        }
        done
    }

    pub(crate) fn delegate(
        &self,
        front: &dyn Front,
        (name, label): (&str, &str),
        prompt: &str,
    ) -> Result<(String, String), String> {
        let agent = self.helper(name)?;
        let mut thread = self.open(agent.name(), label);
        if agent.inherits() {
            thread.messages = super::agent_tool::inherited(&held(&self.seen), crate::notes::FORKED);
        }
        let id = thread.id.clone();
        let args = object(vec![
            ("subagent_type", string(name)),
            ("description", string(label)),
            ("prompt", string(prompt)),
        ]);
        self.talk(front, thread, prompt, &args)
            .map(|report| (id, report))
    }

    pub(crate) fn carry(
        &self,
        front: &dyn Front,
        (thread, message): (&str, &str),
        started: &Started,
    ) -> Result<String, String> {
        let Some(mut found) = held(self.threads).take(thread) else {
            return Err(format!(
                "no agent thread of this session is called {thread}; use the id of a thread an agent ran in"
            ));
        };
        found.place.started_by = started.to_vec();
        let args = object(vec![("to", string(thread)), ("message", string(message))]);
        self.talk(front, found, message, &args)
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
            kept: false,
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
        let _sitting = self.sit(&thread.id, &thread.agent);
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

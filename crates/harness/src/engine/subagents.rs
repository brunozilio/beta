use super::threads::Thread;
use super::{Engine, Seat};
use json::Value;
use sdk::hook::{Event, Update};
use sdk::{Agent, Front};

pub(super) enum Began {
    Here(String),
    Elsewhere(String),
}

impl Engine<'_> {
    fn thread_seat<'s>(&'s self, front: &'s dyn Front, thread: &'s Thread) -> Seat<'s> {
        Seat {
            thread: &thread.id,
            main: false,
            front,
            started: &thread.place.started_by,
            messages: &thread.messages,
            root: thread.place.root.as_deref().unwrap_or(&self.host.root),
        }
    }

    pub(super) fn starting(
        &self,
        front: &dyn Front,
        thread: &mut Thread,
        agent: &dyn Agent,
        (prompt, args): (&str, &Value),
    ) -> Result<Began, String> {
        if !self.hooked("SubagentStart") {
            return Ok(Began::Here(prompt.to_string()));
        }
        let root = thread.place.root.as_deref().unwrap_or(&self.host.root);
        let event = Event::SubagentStart {
            agent: &thread.agent,
            thread: &thread.id,
            prompt,
            fork: agent.fork(),
            args,
            root,
            messages: &thread.messages,
        };
        let (answer, updates) = self.fire_each(&self.thread_seat(front, thread), &event);
        if let Some(reason) = answer.block {
            return Err(reason);
        }
        let mut prompt = prompt.to_string();
        let mut report = None;
        for update in updates {
            match update {
                Update::Prompt(named) => prompt = named,
                Update::Root(root) => thread.place.root = Some(root),
                Update::Report(said) => report = Some(said),
                _ => {}
            }
        }
        Ok(report.map_or(Began::Here(prompt), Began::Elsewhere))
    }

    pub(super) fn stopping(
        &self,
        front: &dyn Front,
        thread: &Thread,
        (done, stopped): (Result<String, String>, bool),
        before: usize,
    ) -> Result<String, String> {
        if !self.hooked("SubagentStop") {
            return done;
        }
        let (ok, report) = match &done {
            Ok(said) => (true, said.as_str()),
            Err(said) => (false, said.as_str()),
        };
        let event = Event::SubagentStop {
            agent: &thread.agent,
            thread: &thread.id,
            ok,
            stopped,
            kept: thread.kept,
            report,
            messages: thread.messages.get(before..).unwrap_or_default(),
        };
        let answer = self.fire(&self.thread_seat(front, thread), &event);
        match (answer.update, done) {
            (Some(Update::Report(report)), Ok(_)) => Ok(report),
            (Some(Update::Report(report)), Err(_)) => Err(report),
            (_, done) => done,
        }
    }
}

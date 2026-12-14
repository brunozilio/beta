use super::{Engine, Seat};
use crate::dispatch::Started;
use json::Value;
use runtime::held;
use sdk::hook::{Core, Event, HookResult, Llm};
use sdk::{Front, Message};

pub(super) struct Lent<'l> {
    pub(super) engine: &'l Engine<'l>,
    pub(super) thread: &'l str,
    pub(super) main: bool,
    pub(super) front: &'l dyn Front,
    pub(super) root: &'l str,
    pub(super) started: &'l Started,
}

impl Lent<'_> {
    fn seat(&self) -> Seat<'_> {
        Seat {
            thread: self.thread,
            main: self.main,
            front: self.front,
            started: self.started,
            messages: &[],
            root: self.root,
        }
    }
}

impl Core for Lent<'_> {
    fn messages(&self) -> Vec<Message> {
        match self.main {
            true => held(&self.engine.seen).clone(),
            false => Vec::new(),
        }
    }

    fn skills(&self) -> Vec<String> {
        held(self.engine.gate).loaded()
    }

    fn llm(&self, request: Llm) -> Result<String, String> {
        let consulted = self.engine.consult(&self.seat(), self.started, request);
        consulted.map_err(|refusal| refusal.message)
    }

    fn tool(&self, name: &str, args: &Value) -> Result<String, String> {
        self.engine
            .hook_tool(&self.seat(), self.started, name, args)
    }

    fn agent(&self, name: &str, prompt: &str) -> Result<String, String> {
        self.engine.hook_agent(self.started, name, prompt)
    }

    fn searches(&self) -> bool {
        self.engine.searches()
    }

    fn search(&self, query: &str) -> Result<Vec<sdk::Hit>, String> {
        self.engine.search(query)
    }

    fn fire(&self, event: &Event) -> HookResult {
        self.engine.fire(&self.seat(), event)
    }
}

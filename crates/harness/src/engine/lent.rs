use super::{Engine, Seat};
use crate::dispatch::Started;
use json::Value;
use runtime::held;
use sdk::hook::{By, Core, Event, HookResult, Llm, Thread, TurnRef};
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
        let seat = self.seat();
        let by = self.engine.caller(&seat);
        self.engine.hook_tool(by, &seat, self.started, (name, args))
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

    fn set_metadata(&self, metadata: Value) {
        *held(self.engine.metadata) = metadata;
    }

    fn turn(&self) -> TurnRef {
        let engine = self.engine;
        let made = held(engine.spend).count().saturating_sub(engine.begun.from);
        TurnRef {
            number: engine.turn,
            started_ms: engine.begun.at_ms,
            calls: made as u64,
        }
    }

    fn by(&self) -> Option<By<'_>> {
        Some(match self.started.last() {
            Some((hook, event)) => By::Hook { hook, event },
            None => By::Agent(self.thread),
        })
    }

    fn span(&self) -> (String, String) {
        let scope = self.engine.trail.parent(self.thread);
        (scope.trace, scope.span)
    }

    fn set_task(&self, task: Option<&str>) {
        *held(self.engine.task) = task.map(str::to_string);
    }

    fn session(&self) -> String {
        self.engine.conversation.to_string()
    }

    fn threads(&self) -> Vec<Thread> {
        held(self.engine.threads).listed()
    }

    fn tell(&self, thread: &str, message: &str) -> Result<String, String> {
        self.engine
            .carry(self.front, (thread, message), self.started)
    }
}

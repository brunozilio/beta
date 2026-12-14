use super::{Engine, Seat};
use crate::dispatch::Started;
use json::Value;
use runtime::held;
use sdk::hook::{Core, Event, HookResult, Llm, Thread};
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

    fn set_metadata(&self, metadata: Value) {
        *held(self.engine.metadata) = metadata;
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
        let Some(found) = held(self.engine.threads).take(thread) else {
            return Err(format!(
                "no agent thread of this session is called {thread}; use the id of a thread an agent ran in"
            ));
        };
        let args = json::Value::Object(vec![
            ("to".to_string(), json::Value::String(thread.to_string())),
            (
                "message".to_string(),
                json::Value::String(message.to_string()),
            ),
        ]);
        self.engine.talk(self.front, found, message, &args)
    }
}

use super::Session;
use crate::dispatch::{self, Moment, Reach, Started, listened};
use crate::engine::{MAIN, tool_ctx};
use crate::gate::Gate;
use json::Value;
use runtime::held;
use sdk::Message;
use sdk::Show;
use sdk::hook::{Event, HookResult, Llm, SpanRef, TurnRef, Work};
use std::sync::Mutex;

pub(super) struct Hooked {
    pub(super) metadata: Mutex<Value>,
    pub(super) turns: u64,
    pub(super) woken: Mutex<Vec<String>>,
}

impl Default for Hooked {
    fn default() -> Self {
        Hooked {
            metadata: Mutex::new(Value::Object(Vec::new())),
            turns: 0,
            woken: Mutex::new(Vec::new()),
        }
    }
}

struct Resting<'r> {
    messages: &'r [Message],
    gate: &'r Mutex<Gate>,
    woken: &'r Mutex<Vec<String>>,
    front: &'r dyn sdk::Front,
}

fn outside(started: &Started) -> String {
    let event = started.last().map_or("", |(_, event)| event.as_str());
    format!(
        "a hook can reach the model or a tool only while a turn runs, and {event} comes outside one; do this work at UserPromptSubmit or TurnEnd"
    )
}

impl Reach for Resting<'_> {
    fn messages(&self) -> Vec<Message> {
        self.messages.to_vec()
    }

    fn skills(&self) -> Vec<String> {
        held(self.gate).loaded()
    }

    fn llm(&self, started: &Started, _request: Llm) -> Result<String, String> {
        Err(outside(started))
    }

    fn tool(&self, started: &Started, _name: &str, _args: &Value) -> Result<String, String> {
        Err(outside(started))
    }

    fn work(&self, started: &Started, work: Work) -> Option<Work> {
        match work {
            Work::Message(text) => held(self.woken).push(text),
            Work::Tool { .. } | Work::Agent { .. } => {
                let hook = started.last().map_or("", |(hook, _)| hook.as_str());
                let note = format!("The {hook} hook asked for work: {}", outside(started));
                self.front.show(&Show::Note(&note));
            }
        }
        None
    }
}

impl Session<'_> {
    pub fn fire(&self, event: &Event) -> HookResult {
        if !listened(&self.parts.hooks, event.name()) {
            return HookResult::default();
        }
        let host = self.host;
        let tools = tool_ctx(host, host.front);
        let reach = Resting {
            messages: &self.messages,
            gate: &self.gate,
            woken: &self.hooked.woken,
            front: host.front,
        };
        let moment = Moment {
            hooks: &self.parts.hooks,
            own: &[],
            front: host.front,
            session: &self.id,
            metadata: &self.hooked.metadata,
            turn: TurnRef {
                number: self.hooked.turns,
                ..TurnRef::default()
            },
            thread: MAIN,
            main: true,
            tools: &tools,
            started: &[],
            reach: &reach,
            span: SpanRef::default(),
        };
        dispatch::fire(&moment, event)
    }

    pub(super) fn ended(&self) {
        if !self.id.is_empty() {
            self.fire(&Event::SessionEnd);
        }
    }

    pub(super) fn rewritten(&self, by: &str) {
        self.fire(&Event::ConversationRewritten {
            messages: &self.messages,
            by,
        });
    }

    pub(super) fn idle(&self) -> bool {
        self.fire(&Event::Idle);
        !held(&self.hooked.woken).is_empty()
    }

    pub(super) fn woken(&self) -> Vec<String> {
        std::mem::take(&mut *held(&self.hooked.woken))
    }
}

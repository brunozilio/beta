use super::Session;
use crate::dispatch::{self, Moment, Reach, Started, listened};
use crate::engine::{MAIN, tool_ctx};
use crate::gate::Gate;
use json::Value;
use runtime::held;
use sdk::Message;
use sdk::hook::{Event, HookResult, Llm, TurnRef, Work};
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
        };
        let moment = Moment {
            hooks: &self.parts.hooks,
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
        let asked = self.fire(&Event::Idle).run.into_iter();
        let woke: Vec<String> = asked
            .filter_map(|work| match work {
                Work::Message(text) => Some(text),
                Work::Tool { .. } | Work::Agent { .. } => None,
            })
            .collect();
        let waking = !woke.is_empty();
        held(&self.hooked.woken).extend(woke);
        waking
    }

    pub(super) fn woken(&self) -> Vec<String> {
        std::mem::take(&mut *held(&self.hooked.woken))
    }
}

use super::held;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const TOOL: &str = "TodoWrite";
const IDLE: usize = 10;

const STALE: &str = "The todo list has not changed in the last 10 tool calls. If the work moved on, update it with TodoWrite; if the list no longer fits the task, replace it. Do not mention this note to the person.";

#[derive(Default)]
struct State {
    used: bool,
    idle: usize,
}

#[derive(Default)]
pub struct Todo {
    state: Mutex<State>,
}

impl Reminder for Todo {
    fn name(&self) -> &'static str {
        "todo"
    }

    fn begin(&self) {
        *held(&self.state) = State::default();
    }

    fn after(&self, _ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        let mut state = held(&self.state);
        if !main {
            return None;
        }
        if past.tool == TOOL {
            *state = State {
                used: true,
                idle: 0,
            };
            return None;
        }
        if !state.used {
            return None;
        }
        state.idle += 1;
        if state.idle < IDLE {
            return None;
        }
        state.idle = 0;
        Some(STALE.to_string())
    }
}

#[cfg(test)]
mod tests;

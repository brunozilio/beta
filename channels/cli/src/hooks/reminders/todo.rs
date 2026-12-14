use super::held;
use super::hooked::{AFTER, Group, Reminded, START, context, done};
use sdk::{Past, ToolCtx};
use std::sync::Mutex;

const TOOL: &str = "TodoWrite";
const IDLE: usize = 10;
const LONGEST: usize = 80;

fn stale(calls: usize) -> String {
    format!(
        "The todo list has not changed in the last {calls} tool calls. If the work moved on, update it with TodoWrite; if the list no longer fits the task, replace it. Do not mention this note to the person."
    )
}

struct State {
    used: bool,
    idle: usize,
    wait: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            used: false,
            idle: 0,
            wait: IDLE,
        }
    }
}

#[derive(Default)]
pub struct Todo {
    state: Mutex<State>,
}

impl Todo {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("todo", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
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
                ..State::default()
            };
            return None;
        }
        if !state.used {
            return None;
        }
        state.idle += 1;
        if state.idle < state.wait {
            return None;
        }
        let said = stale(state.idle);
        state.idle = 0;
        state.wait = (state.wait * 2).min(LONGEST);
        Some(said)
    }
}

#[cfg(test)]
mod tests;

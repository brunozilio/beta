use super::held;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const CHANGES: [&str; 2] = ["Edit", "Write"];
const RUNS: [&str; 1] = ["Bash"];

const UNVERIFIED_CHANGE: &str = "You changed files and ran nothing after the last change. Run the relevant build or tests, or say plainly in your answer why you cannot.";

#[derive(Default)]
struct State {
    changed: bool,
    reminded: bool,
}

#[derive(Default)]
pub struct Verify {
    state: Mutex<State>,
}

impl Reminder for Verify {
    fn name(&self) -> &'static str {
        "verify"
    }

    fn begin(&self) {
        *held(&self.state) = State::default();
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        *held(&self.state) = State::default();
        None
    }

    fn after(&self, _ctx: &ToolCtx, past: &Past, main: bool) -> Option<String> {
        let mut state = held(&self.state);
        let tool = past.tool.as_str();
        if main && past.ok && CHANGES.contains(&tool) {
            state.changed = true;
        }
        if main && RUNS.contains(&tool) {
            state.changed = false;
        }
        None
    }

    fn stopping(&self, _ctx: &ToolCtx, _answer: &str) -> Option<String> {
        let mut state = held(&self.state);
        if state.reminded || !state.changed {
            return None;
        }
        state.reminded = true;
        Some(UNVERIFIED_CHANGE.to_string())
    }
}

#[cfg(test)]
mod tests;

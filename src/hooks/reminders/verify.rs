use super::held;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const CHANGES: [&str; 2] = ["edit_file", "write_file"];
const RUNS: [&str; 2] = ["bash", "bash_background"];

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
mod tests {
    use super::Verify;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;

    #[test]
    fn an_answer_after_an_edit_with_nothing_run_is_sent_back_once_per_message() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let verify = Verify::default();
        verify.after(&ctx, &past("edit_file", "{}", true), true);
        let note = verify.stopping(&ctx, "Done.").unwrap();
        assert!(note.contains("Run the relevant build or tests"));
        assert_eq!(verify.stopping(&ctx, "Done."), None);
        verify.message(&ctx, false);
        assert_eq!(verify.stopping(&ctx, "Done."), None);
        verify.after(&ctx, &past("write_file", "{}", true), true);
        assert!(verify.stopping(&ctx, "Done.").is_some());
    }

    #[test]
    fn a_command_run_after_the_last_change_is_enough() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let verify = Verify::default();
        verify.after(&ctx, &past("edit_file", "{}", true), true);
        verify.after(&ctx, &past("bash", "{}", false), true);
        assert_eq!(verify.stopping(&ctx, "Done."), None);
        verify.after(&ctx, &past("bash_background", "{}", true), true);
        verify.after(&ctx, &past("write_file", "{}", true), true);
        verify.after(&ctx, &past("read_file", "{}", true), true);
        assert!(verify.stopping(&ctx, "Done.").is_some());
    }

    #[test]
    fn nothing_changed_by_the_main_agent_is_never_sent_back() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let verify = Verify::default();
        verify.after(&ctx, &past("read_file", "{}", true), true);
        verify.after(&ctx, &past("edit_file", "{}", false), true);
        verify.after(&ctx, &past("edit_file", "{}", true), false);
        assert_eq!(verify.stopping(&ctx, "Done."), None);
    }

    #[test]
    fn starting_again_forgets_a_change() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let verify = Verify::default();
        verify.after(&ctx, &past("edit_file", "{}", true), true);
        verify.begin();
        assert_eq!(verify.stopping(&ctx, "Done."), None);
    }
}

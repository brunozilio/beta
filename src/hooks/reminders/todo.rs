use super::held;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const TOOL: &str = "todo_write";
const IDLE: usize = 10;

const STALE: &str = "The todo list has not changed in the last 10 tool calls. If the work moved on, update it with todo_write; if the list no longer fits the task, replace it. Do not mention this note to the person.";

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
mod tests {
    use super::{TOOL, Todo};
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;

    #[test]
    fn an_idle_todo_list_is_brought_up_every_ten_steps_only_once_it_was_used() {
        let bed = Bed::default();
        let todo = Todo::default();
        let step = |tool: &str| todo.after(&bed.ctx(), &past(tool, "{}", true), true);
        assert!((0..20).all(|_| step("bash").is_none()));
        assert_eq!(step(TOOL), None);
        let said: Vec<bool> = (0..20).map(|_| step("bash").is_some()).collect();
        assert_eq!(said.iter().filter(|said| **said).count(), 2);
        assert!(said[9] && said[19]);
    }

    #[test]
    fn a_helper_agent_never_moves_the_count() {
        let bed = Bed::default();
        let todo = Todo::default();
        todo.after(&bed.ctx(), &past(TOOL, "{}", true), true);
        let helper =
            (0..20).filter_map(|_| todo.after(&bed.ctx(), &past("bash", "{}", true), false));
        assert_eq!(helper.count(), 0);
    }
}

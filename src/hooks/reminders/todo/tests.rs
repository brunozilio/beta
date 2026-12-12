use super::{TOOL, Todo};
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

#[test]
fn an_idle_todo_list_is_brought_up_every_ten_steps_only_once_it_was_used() {
    let bed = Bed::default();
    let todo = Todo::default();
    let step = |tool: &str| todo.after(&bed.ctx(), &past(tool, "{}", true), true);
    assert!((0..20).all(|_| step("Bash").is_none()));
    assert_eq!(step(TOOL), None);
    let said: Vec<bool> = (0..20).map(|_| step("Bash").is_some()).collect();
    assert_eq!(said.iter().filter(|said| **said).count(), 2);
    assert!(said[9] && said[19]);
}

#[test]
fn a_helper_agent_never_moves_the_count() {
    let bed = Bed::default();
    let todo = Todo::default();
    todo.after(&bed.ctx(), &past(TOOL, "{}", true), true);
    let helper = (0..20).filter_map(|_| todo.after(&bed.ctx(), &past("Bash", "{}", true), false));
    assert_eq!(helper.count(), 0);
}

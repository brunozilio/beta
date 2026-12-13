use super::{TOOL, Todo};
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

#[test]
fn an_idle_todo_list_is_brought_up_after_ten_steps_only_once_it_was_used() {
    let bed = Bed::default();
    let todo = Todo::default();
    let step = |tool: &str| todo.after(&bed.ctx(), &past(tool, "{}", true), true);
    assert!((0..20).all(|_| step("Bash").is_none()));
    assert_eq!(step(TOOL), None);
    let said: Vec<Option<String>> = (0..10).map(|_| step("Bash")).collect();
    assert!(said[..9].iter().all(Option::is_none));
    assert!(
        said[9]
            .as_deref()
            .is_some_and(|text| text.contains("last 10 tool calls"))
    );
}

#[test]
fn each_reminder_doubles_the_wait_for_the_next_up_to_eighty_steps() {
    let bed = Bed::default();
    let todo = Todo::default();
    let step = |tool: &str| todo.after(&bed.ctx(), &past(tool, "{}", true), true);
    step(TOOL);
    let said: Vec<usize> = (1..=310).filter(|_| step("Bash").is_some()).collect();
    assert_eq!(said, vec![10, 30, 70, 150, 230, 310]);
}

#[test]
fn updating_the_list_brings_the_wait_back_to_ten_steps() {
    let bed = Bed::default();
    let todo = Todo::default();
    let step = |tool: &str| todo.after(&bed.ctx(), &past(tool, "{}", true), true);
    step(TOOL);
    assert_eq!((0..30).filter(|_| step("Bash").is_some()).count(), 2);
    step(TOOL);
    let said: Vec<bool> = (0..10).map(|_| step("Bash").is_some()).collect();
    assert!(said[9] && said[..9].iter().all(|said| !said));
}

#[test]
fn a_helper_agent_never_moves_the_count() {
    let bed = Bed::default();
    let todo = Todo::default();
    todo.after(&bed.ctx(), &past(TOOL, "{}", true), true);
    let helper = (0..20).filter_map(|_| todo.after(&bed.ctx(), &past("Bash", "{}", true), false));
    assert_eq!(helper.count(), 0);
}

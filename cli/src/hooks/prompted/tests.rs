use super::{backgrounded, prompted};
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::{BACKGROUND, DELEGATED};
use sdk::hook::{Event, Update};

#[test]
fn an_agent_handed_a_task_is_told_last_that_no_agent_speaks_for_the_person() {
    let bed = Bed::default();
    let hooks = prompted();
    let event = Event::SystemPrompt {
        system: "base",
        agents: &[],
        skills: &[],
    };
    let told = fired(&hooks, &bed.ctx(), &event, false).update;
    assert_eq!(told, Some(Update::System(format!("base\n\n{DELEGATED}"))));
    assert!(fired(&hooks, &bed.ctx(), &event, true).is_empty());
}

#[test]
fn only_a_session_moved_to_the_background_tells_its_main_agent_how_to_report() {
    let bed = Bed::default();
    let hooks = prompted();
    let event = Event::SystemPrompt {
        system: "base",
        agents: &[],
        skills: &[],
    };
    fired(&hooks, &bed.ctx(), &backgrounded(), true);
    let told = fired(&hooks, &bed.ctx(), &event, true).update;
    assert_eq!(told, Some(Update::System(format!("base\n\n{BACKGROUND}"))));
    let delegated = fired(&hooks, &bed.ctx(), &event, false).update;
    assert_eq!(
        delegated,
        Some(Update::System(format!("base\n\n{DELEGATED}")))
    );
}

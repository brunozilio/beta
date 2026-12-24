use super::prompted;
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::DELEGATED;
use sdk::hook::{Event, Update};

#[test]
fn an_agent_handed_a_task_is_told_last_that_no_agent_speaks_for_the_person() {
    let bed = Bed::default();
    let hooks = [prompted()];
    let event = Event::SystemPrompt {
        system: "base",
        agents: &[],
        skills: &[],
    };
    let told = fired(&hooks, &bed.ctx(), &event, false).update;
    assert_eq!(told, Some(Update::System(format!("base\n\n{DELEGATED}"))));
    assert!(fired(&hooks, &bed.ctx(), &event, true).is_empty());
}

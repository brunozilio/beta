use super::hook;
use crate::hooks::reminders::testing::{Bed, fired};
use crate::prompts::STOPPED;
use sdk::hook::{Event, Update};

fn stopped(stopped: bool) -> Option<Update> {
    let event = Event::SubagentStop {
        agent: "scout",
        thread: "scout-1",
        ok: true,
        stopped,
        kept: true,
        report: "half done",
        messages: &[],
    };
    fired(&[hook()], &Bed::default().ctx(), &event, false).update
}

#[test]
fn a_stopped_agent_s_report_says_the_person_stopped_it() {
    assert_eq!(
        stopped(true),
        Some(Update::Report(format!("{STOPPED}half done")))
    );
    assert_eq!(stopped(false), None);
}

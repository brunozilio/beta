use super::hook;
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::{Event, Update};

fn reported(ok: bool, kept: bool) -> Option<Update> {
    let event = Event::SubagentStop {
        agent: "scout",
        thread: "scout-1",
        ok,
        stopped: false,
        kept,
        report: "found it",
        messages: &[],
    };
    fired(&[hook()], &Bed::default().ctx(), &event, false).update
}

#[test]
fn a_kept_thread_s_report_ends_with_how_to_carry_it_on() {
    let Some(Update::Report(report)) = reported(true, true) else {
        panic!("a kept thread's report gets its footer");
    };
    assert!(
        report.starts_with("found it\n\n[agent scout-1:"),
        "{report}"
    );
    assert!(report.contains("SendMessage to scout-1"), "{report}");
}

#[test]
fn a_failed_run_or_a_thread_not_kept_gets_no_footer() {
    assert_eq!(reported(false, true), None);
    assert_eq!(reported(true, false), None);
}

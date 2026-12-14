use super::{Current, judge};
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::Attempt;
use sdk::hook::Event;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn change(bed: &Bed) -> Attempt<'_> {
    Attempt {
        tool: "Bash",
        args: &json::Value::Null,
        read_only: false,
        edits: false,
        paths: &[],
        root: "/work",
        files: &bed.disk,
        skill: None,
    }
}

#[test]
fn the_mode_the_session_is_in_decides_a_call_that_changes_something() {
    let bed = Bed::default();
    let attempt = change(&bed);
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let current = Current::default();
    let hooks = [judge(&current)];
    let asked = fired(&hooks, &bed.ctx(), &event, true);
    assert!(asked.is_empty());
    let at = Arc::new(AtomicUsize::new(3));
    current.follow(Arc::clone(&at));
    assert!(fired(&hooks, &bed.ctx(), &event, true).allow);
    at.store(2, Ordering::SeqCst);
    let refused = fired(&hooks, &bed.ctx(), &event, false).block;
    assert!(refused.is_some_and(|reason| reason.starts_with("plan mode is on")));
    at.store(1, Ordering::SeqCst);
    assert!(fired(&hooks, &bed.ctx(), &event, true).is_empty());
}

#[test]
fn a_read_is_allowed_in_every_mode() {
    let bed = Bed::default();
    let attempt = Attempt {
        read_only: true,
        ..change(&bed)
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let current = Current::default();
    let at = Arc::new(AtomicUsize::new(0));
    current.follow(Arc::clone(&at));
    let hooks = [judge(&current)];
    for mode in 0..4 {
        at.store(mode, Ordering::SeqCst);
        assert!(fired(&hooks, &bed.ctx(), &event, true).allow, "{mode}");
    }
}

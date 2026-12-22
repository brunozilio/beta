use super::{Current, judge};
use crate::hooks::reminders::testing::{Bed, Still, fired, fired_in};
use sdk::Attempt;
use sdk::hook::Event;
use std::sync::atomic::Ordering;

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
    assert!(!asked.allow && asked.block.is_none());
    let at = current.index();
    at.store(3, Ordering::SeqCst);
    assert!(fired(&hooks, &bed.ctx(), &event, true).allow);
    at.store(2, Ordering::SeqCst);
    let refused = fired(&hooks, &bed.ctx(), &event, false).block;
    assert!(refused.is_some_and(|reason| reason.starts_with("plan mode is on")));
    at.store(1, Ordering::SeqCst);
    let asked = fired(&hooks, &bed.ctx(), &event, true);
    assert!(!asked.allow && asked.block.is_none());
}

#[test]
fn the_main_agent_s_mode_is_kept_in_the_metadata_and_a_task_s_metadata_sets_it() {
    let bed = Bed::default();
    let attempt = change(&bed);
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let current = Current::default();
    current.set(1);
    let still = Still::default();
    fired_in(&[judge(&current)], &bed.ctx(), &event, (true, &still));
    let metadata = still.metadata.lock().unwrap().clone();
    assert_eq!(
        metadata.get("mode").and_then(json::Value::as_str),
        Some("accept_edits")
    );
    let later = Current::default();
    later.take(&metadata);
    assert_eq!(later.name(), "accept_edits");
    later.take(&json::Value::Null);
    assert_eq!(later.at(), 1);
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
    let at = current.index();
    let hooks = [judge(&current)];
    for mode in 0..4 {
        at.store(mode, Ordering::SeqCst);
        assert!(fired(&hooks, &bed.ctx(), &event, true).allow, "{mode}");
    }
}

#[test]
fn a_command_the_person_always_allowed_runs_without_asking_and_plan_mode_still_refuses_it() {
    let bed = Bed::default();
    let status = json::parse(r#"{"command":"git status"}"#).unwrap();
    let fed = json::parse(r#"{"command":"git status < evil"}"#).unwrap();
    let literal = json::parse(r#"{"command":"touch 'a*'"}"#).unwrap();
    let expanded = json::parse(r#"{"command":"touch a*"}"#).unwrap();
    let push = json::parse(r#"{"command":"git push --force"}"#).unwrap();
    let current = Current::default();
    let hooks = [judge(&current)];
    let fire = |args: &json::Value, main: bool| {
        let attempt = Attempt {
            args,
            ..change(&bed)
        };
        let event = Event::PreToolUse {
            attempt: &attempt,
            past: &[],
        };
        fired(&hooks, &bed.ctx(), &event, main)
    };
    assert!(!fire(&status, true).allow);
    current.always().remember("Bash");
    assert!(fire(&status, true).allow);
    assert!(!fire(&push, true).allow);
    assert!(!fire(&fed, true).allow);
    assert!(!fire(&status, false).allow);
    assert!(!fire(&literal, true).allow);
    current.always().remember("Bash");
    assert!(fire(&literal, true).allow);
    assert!(!fire(&expanded, true).allow);
    current.index().store(2, Ordering::SeqCst);
    assert!(fire(&status, true).block.is_some());
    current.index().store(0, Ordering::SeqCst);
    assert!(!fire(&status, true).allow);
}

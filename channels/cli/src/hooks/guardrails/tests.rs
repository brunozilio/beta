use super::all;
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::Event;

#[test]
fn every_guardrail_has_its_own_name() {
    let guards = all(Vec::new(), &json::Value::Null, "/home/me");
    let mut names: Vec<&str> = guards.hooks.iter().map(|each| each.name()).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}

#[test]
fn a_folder_added_to_the_session_widens_the_workspace_the_hooks_hold() {
    let guards = all(Vec::new(), &json::Value::Null, "/home/me");
    let bed = Bed::default();
    let paths = ["/elsewhere/notes.md".to_string()];
    let args = json::Value::Null;
    let attempt = sdk::Attempt {
        tool: "Read",
        args: &args,
        read_only: true,
        edits: false,
        paths: &paths,
        root: "/work",
        files: &bed.disk,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let refused = fired(&guards.hooks, &bed.ctx(), &event, true).block;
    assert!(refused.is_some_and(|reason| reason.starts_with("blocked by the workspace guardrail")));
    let added = Event::FolderAdded {
        folder: "/elsewhere",
    };
    fired(&guards.hooks, &bed.ctx(), &added, true);
    assert_eq!(fired(&guards.hooks, &bed.ctx(), &event, true).block, None);
}

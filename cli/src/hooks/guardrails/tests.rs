use super::all;
use crate::hooks::reminders::testing::{Bed, fired};
use sdk::hook::Event;

#[test]
fn every_guardrail_has_its_own_name() {
    let guards = all(
        Vec::new(),
        &json::Value::Null,
        "/home/me",
        "/home/me/.store",
    );
    let mut names: Vec<&str> = guards.hooks.iter().map(|each| each.name()).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}

#[test]
fn a_folder_added_to_the_session_widens_the_workspace_the_hooks_hold() {
    let guards = all(
        Vec::new(),
        &json::Value::Null,
        "/home/me",
        "/home/me/.store",
    );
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

fn written(guards: &super::Guards, root: &str, path: &str) -> sdk::hook::HookResult {
    let bed = Bed::default();
    let paths = [path.to_string()];
    let args = json::Value::Null;
    let attempt = sdk::Attempt {
        tool: "Write",
        args: &args,
        read_only: false,
        edits: true,
        paths: &paths,
        root,
        files: &bed.disk,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    fired(&guards.hooks, &bed.ctx(), &event, true)
}

#[test]
fn the_harness_configuration_of_a_root_that_is_no_checkout_is_written_only_once_the_person_confirms()
 {
    let guards = all(
        Vec::new(),
        &json::Value::Null,
        "/home/me",
        "/home/me/.store",
    );
    let root = "/data/tasks/T-1";
    for kept in [
        "settings.json",
        "settings.local.json",
        "hooks/run.sh",
        "skills/x/SKILL.md",
        "agents/a.md",
        "workflows/w/flow.json",
    ] {
        let path = toolbox::brand::fill(&format!("{root}/{{folder}}/{kept}"));
        let answered = written(&guards, root, &path);
        assert_eq!(answered.block, None, "{path}");
        let asked = answered.confirm.unwrap_or_default();
        assert!(
            asked.starts_with("the configuration guardrail asks"),
            "{path}"
        );
    }
    let notes = written(&guards, root, "/data/tasks/T-1/repo/notes.md");
    assert_eq!((notes.block, notes.confirm), (None, None));
}

#[test]
fn a_write_into_a_git_folder_is_made_only_once_the_person_confirms() {
    let guards = all(Vec::new(), &json::Value::Null, "/home/me", "/home/me/.beta");
    let answered = written(&guards, "/data/app", "/data/app/.git/hooks/pre-commit");
    assert_eq!(answered.block, None);
    let asked = answered.confirm.unwrap_or_default();
    assert!(asked.starts_with("the git guardrail asks"));
}

#[test]
fn a_refusal_as_it_is_written_is_read_whole_by_every_translation() {
    let trees = super::Worktrees::new(vec!["/work/app".to_string()], &json::Value::Null, "/home");
    let said = |tool: &str, args: &str, paths: &[&str]| {
        let held = super::testing::attempt(tool, args, paths);
        let judged = [
            super::Hooks.check(&held.get(), &[]),
            super::Scratch.check(&held.get(), &[]),
            trees.check(&held.get(), &[]),
        ];
        judged.into_iter().find_map(Result::err).unwrap()
    };
    let ran = |command: &str| said("Bash", &format!(r#"{{"command":"{command}"}}"#), &[]);
    for reason in [
        ran("make build"),
        ran("ls $(pwd)"),
        ran("git commit --no-verify -m x"),
        said("Read", "{}", &["/tmp/check.log"]),
        said("Bash", "{}", &["/etc/hosts"]),
        said("Write", "{}", &["src/main.rs"]),
        said("RunSlashCommand", r#"{"command":"/config"}"#, &[]),
    ] {
        for language in ["pt", "es", "fr", "de", "it"] {
            let told = words::translate_in(language, &reason);
            assert_ne!(told, reason, "{language}");
            for english in [" the ", " which ", "substitution, variable, subshell or"] {
                assert!(!told.contains(english), "{language}: {told}");
            }
        }
    }
}

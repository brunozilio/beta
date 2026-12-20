use super::Rules;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::ports::Files;

#[test]
fn the_rules_file_at_the_root_joins_the_prompt_and_a_missing_one_adds_nothing() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    let rules = Rules::default();
    assert_eq!(rules.system(&ctx, true), None);
    files
        .write("/work/AGENTS.md", "  Run `make test`.\n")
        .unwrap();
    rules.begin();
    let joined = rules.system(&ctx, true).unwrap();
    assert!(joined.contains("from AGENTS.md") && joined.ends_with("Run `make test`."));
    files.write("/work/AGENTS.md", &"x".repeat(25_000)).unwrap();
    rules.begin();
    assert!(
        rules
            .system(&ctx, true)
            .unwrap()
            .contains("cut at 20000 characters")
    );
}

#[test]
fn the_prompt_keeps_the_rules_of_the_start_and_a_change_is_a_note_on_the_next_message_once() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files.write("/work/AGENTS.md", "Run `make test`.").unwrap();
    let rules = Rules::default();
    assert_eq!(rules.message(&ctx, true), None);
    let first = rules.system(&ctx, true);
    files.write("/work/AGENTS.md", "Run `make check`.").unwrap();
    assert_eq!(rules.system(&ctx, true), first);
    let said = rules.message(&ctx, false).unwrap();
    assert!(said.contains("changed since") && said.ends_with("Run `make check`."));
    assert_eq!(rules.message(&ctx, false), None);
    assert_eq!(rules.system(&ctx, true), first);
    files.remove("/work/AGENTS.md").unwrap();
    assert!(rules.message(&ctx, false).unwrap().contains("was removed"));
    rules.begin();
    assert_eq!(rules.system(&ctx, true), None);
}

#[test]
fn the_first_touch_of_a_repository_in_the_workspace_tells_its_rules_once() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files.write("/work/orders/.git", "gitdir: x").unwrap();
    files
        .write("/work/orders/AGENTS.md", "Run `mvn verify`.")
        .unwrap();
    files.write("/work/billing/.git", "gitdir: x").unwrap();
    files
        .write("/work/billing/AGENTS.md", "Run `dotnet test`.")
        .unwrap();
    files.write("/work/web/.git", "gitdir: x").unwrap();
    let rules = Rules::default();
    let read = past("Read", r#"{"file_path":"orders/src/Order.java"}"#, true);
    let told = rules.after(&ctx, &read, true).unwrap();
    assert!(told.contains("/work/orders/AGENTS.md") && told.ends_with("Run `mvn verify`."));
    assert_eq!(rules.after(&ctx, &read, true), None);
    let listed = past("Bash", r#"{"command":"cd /work/billing && ls"}"#, true);
    assert!(
        rules
            .after(&ctx, &listed, true)
            .unwrap()
            .ends_with("Run `dotnet test`.")
    );
    let bare = past("Edit", r#"{"file_path":"web/src/app.ts"}"#, true);
    assert_eq!(rules.after(&ctx, &bare, true), None);
    rules.begin();
    assert!(rules.after(&ctx, &read, true).is_some());
}

#[test]
fn only_the_main_agent_and_a_successful_call_inside_the_workspace_are_told() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files.write("/work/orders/.git", "gitdir: x").unwrap();
    files
        .write("/work/orders/AGENTS.md", "Run `mvn verify`.")
        .unwrap();
    files.write("/work/AGENTS.md", "Workspace rules.").unwrap();
    files.write("/work/.git", "gitdir: x").unwrap();
    let rules = Rules::default();
    let read = past("Read", r#"{"file_path":"orders/pom.xml"}"#, true);
    assert_eq!(rules.after(&ctx, &read, false), None);
    let failed = past("Read", r#"{"file_path":"orders/pom.xml"}"#, false);
    assert_eq!(rules.after(&ctx, &failed, true), None);
    let outside = past("Read", r#"{"file_path":"/elsewhere/repo/a.rs"}"#, true);
    assert_eq!(rules.after(&ctx, &outside, true), None);
    let root = past("Read", r#"{"file_path":"README.md"}"#, true);
    assert_eq!(rules.after(&ctx, &root, true), None);
    let escaped = past("Read", r#"{"file_path":"orders/../../etc/x"}"#, true);
    assert_eq!(rules.after(&ctx, &escaped, true), None);
    assert!(rules.after(&ctx, &read, true).is_some());
}

#[test]
fn claude_md_stands_in_when_agents_md_is_missing_or_empty_and_agents_md_wins_when_both_hold_rules()
{
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files
        .write("/work/CLAUDE.md", "No comments in code.")
        .unwrap();
    let rules = Rules::default();
    let joined = rules.system(&ctx, true).unwrap();
    assert!(joined.contains("from CLAUDE.md") && joined.ends_with("No comments in code."));
    files.write("/work/AGENTS.md", "  \n").unwrap();
    rules.begin();
    assert!(rules.system(&ctx, true).unwrap().contains("from CLAUDE.md"));
    files.write("/work/AGENTS.md", "Run `make test`.").unwrap();
    rules.begin();
    let joined = rules.system(&ctx, true).unwrap();
    assert!(joined.contains("from AGENTS.md") && !joined.contains("No comments"));
    files.write("/work/CLAUDE.md", &"x".repeat(25_000)).unwrap();
    files.remove("/work/AGENTS.md").unwrap();
    rules.begin();
    assert!(
        rules
            .system(&ctx, true)
            .unwrap()
            .contains("read the rest of CLAUDE.md with Read")
    );
}

#[test]
fn a_change_of_the_file_the_rules_come_from_is_said_once_naming_both_files() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files.write("/work/AGENTS.md", "Run `make test`.").unwrap();
    files
        .write("/work/CLAUDE.md", "No comments in code.")
        .unwrap();
    let rules = Rules::default();
    assert!(rules.system(&ctx, true).unwrap().contains("from AGENTS.md"));
    files.remove("/work/AGENTS.md").unwrap();
    let said = rules.message(&ctx, false).unwrap();
    assert!(said.starts_with("The rules now come from CLAUDE.md instead of AGENTS.md"));
    assert!(said.ends_with("No comments in code."));
    assert_eq!(rules.message(&ctx, false), None);
    files.write("/work/CLAUDE.md", "Keep files short.").unwrap();
    let said = rules.message(&ctx, false).unwrap();
    assert!(said.starts_with("CLAUDE.md changed since") && said.ends_with("Keep files short."));
    files.remove("/work/CLAUDE.md").unwrap();
    assert!(
        rules
            .message(&ctx, false)
            .unwrap()
            .starts_with("CLAUDE.md was removed")
    );
}

#[test]
fn a_repository_without_agents_md_tells_the_rules_of_its_claude_md() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files.write("/work/orders/.git", "gitdir: x").unwrap();
    files
        .write("/work/orders/CLAUDE.md", "Run `mvn verify`.")
        .unwrap();
    files.write("/work/orders/AGENTS.md", "").unwrap();
    let rules = Rules::default();
    let read = past("Read", r#"{"file_path":"orders/src/Order.java"}"#, true);
    let told = rules.after(&ctx, &read, true).unwrap();
    assert!(told.contains("/work/orders/CLAUDE.md") && told.ends_with("Run `mvn verify`."));
}

fn linked(target: &str) -> crate::tools::testing::Links {
    let links = crate::tools::testing::Links::default();
    for (path, text) in [
        ("/work/CLAUDE.md", "Run `make check`."),
        ("/work/.env", "K=dummy"),
        ("/work/r/.git", "gitdir: x"),
        ("/work/r/a.txt", "a"),
        ("/outside/secret.txt", "dummy-value"),
    ] {
        links.disk.write(path, text).unwrap();
    }
    links.link("/work/AGENTS.md", target);
    links.link("/work/r/AGENTS.md", target);
    links
}

#[test]
fn rules_behind_a_link_that_leaves_the_workspace_or_lands_on_credentials_are_never_read() {
    let bed = Bed::default();
    for target in ["/outside/secret.txt", "/work/.env"] {
        let links = linked(target);
        let ctx = sdk::ToolCtx {
            files: &links,
            ..bed.ctx()
        };
        let rules = Rules::default();
        let joined = rules.system(&ctx, true).unwrap_or_default();
        assert!(!joined.contains("dummy"), "{joined}");
        let read = past("Read", r#"{"file_path":"r/a.txt"}"#, true);
        let told = rules.after(&ctx, &read, true).unwrap_or_default();
        assert!(!told.contains("dummy"), "{told}");
    }
}

#[test]
fn rules_linked_to_another_file_in_the_workspace_are_still_read() {
    let bed = Bed::default();
    let links = linked("/work/CLAUDE.md");
    let ctx = sdk::ToolCtx {
        files: &links,
        ..bed.ctx()
    };
    let joined = Rules::default().system(&ctx, true).unwrap();
    assert!(joined.contains("from AGENTS.md") && joined.ends_with("Run `make check`."));
}

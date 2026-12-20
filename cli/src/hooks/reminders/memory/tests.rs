use super::Memories;
use crate::hooks::guardrails::IGNORED;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::ports::Files;

fn memory() -> String {
    format!("/work/{}/memory", toolbox::brand::folder())
}

#[test]
fn the_main_agent_learns_how_to_save_and_a_subagent_only_reads_the_index() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    let memories = Memories::default();
    assert!(memories.system(&ctx, true).unwrap().starts_with("# Memory"));
    assert_eq!(memories.system(&ctx, false), None);
    files
        .write(
            &format!("{}/MEMORY.md", memory()),
            "- [Tabs](tabs.md) — tabs",
        )
        .unwrap();
    memories.begin();
    let main = memories.system(&ctx, true).unwrap();
    let sub = memories.system(&ctx, false).unwrap();
    assert!(main.starts_with("# Memory") && main.ends_with("> - [Tabs](tabs.md) — tabs"));
    assert!(sub.starts_with("Contents of") && !sub.contains("# Memory"));
}

#[test]
fn the_index_of_the_start_holds_until_a_new_conversation() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    let index = format!("{}/MEMORY.md", memory());
    files.write(&index, "- [A](a.md) — a").unwrap();
    let memories = Memories::default();
    let said = memories.system(&ctx, true);
    files.write(&index, "- [B](b.md) — b").unwrap();
    assert_eq!(memories.system(&ctx, true), said);
    memories.begin();
    assert!(
        memories
            .system(&ctx, true)
            .unwrap()
            .ends_with("> - [B](b.md) — b")
    );
}

#[test]
fn turning_auto_memory_off_leaves_every_prompt_without_it_until_it_is_on_again() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    files
        .write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
        .unwrap();
    let memories = Memories::default();
    memories
        .settings
        .set(&json::parse(r#"{"auto_memory":false}"#).unwrap());
    assert_eq!(memories.system(&ctx, true), None);
    assert_eq!(memories.system(&ctx, false), None);
    memories.settings.set(&json::parse("{}").unwrap());
    assert!(memories.system(&ctx, true).is_some());
}

#[test]
fn saving_a_memory_keeps_the_folder_out_of_git_and_other_writes_do_not() {
    let bed = Bed::default();
    let (files, ctx) = (&bed.disk, bed.ctx());
    let memories = Memories::default();
    let ignore = format!("/work/{}/.gitignore", toolbox::brand::folder());
    let elsewhere = past("Write", r#"{"file_path":"src/a.rs"}"#, true);
    assert_eq!(memories.after(&ctx, &elsewhere, true), None);
    assert!(!files.exists(&ignore));
    let failed = format!(r#"{{"file_path":"{}/x.md"}}"#, memory());
    memories.after(&ctx, &past("Write", &failed, false), true);
    assert!(!files.exists(&ignore));
    let relative = format!(
        r#"{{"file_path":"./{}/memory/x.md"}}"#,
        toolbox::brand::folder()
    );
    assert_eq!(
        memories.after(&ctx, &past("Edit", &relative, true), true),
        None
    );
    assert_eq!(files.read(&ignore).unwrap(), IGNORED);
}

#[test]
fn an_index_behind_a_link_that_leaves_the_workspace_is_never_read() {
    let bed = Bed::default();
    let links = crate::tools::testing::Links::default();
    links
        .disk
        .write("/outside/secret.txt", "dummy-value")
        .unwrap();
    links.link(&format!("{}/MEMORY.md", memory()), "/outside/secret.txt");
    let ctx = sdk::ToolCtx {
        files: &links,
        ..bed.ctx()
    };
    let said = Memories::default().system(&ctx, true).unwrap();
    assert!(!said.contains("dummy-value"), "{said}");
}

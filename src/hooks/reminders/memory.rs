use super::held;
use crate::hooks::guardrails::keep_out_of_git;
use crate::memory::{self, AUTO_MEMORY, INDEX};
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const WRITERS: [&str; 2] = ["Write", "Edit"];

pub struct Memories {
    on: AtomicBool,
    kept: Mutex<Option<String>>,
}

impl Default for Memories {
    fn default() -> Self {
        Memories {
            on: AtomicBool::new(true),
            kept: Mutex::new(None),
        }
    }
}

fn index(ctx: &ToolCtx, folder: &str) -> String {
    let path = format!("{folder}/{INDEX}");
    match ctx.files.exists(&path) {
        true => ctx.files.read(&path).unwrap_or_default(),
        false => String::new(),
    }
}

fn written(ctx: &ToolCtx, past: &Past) -> Option<String> {
    if !past.ok || !WRITERS.contains(&past.tool.as_str()) {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    let path = args.get("file_path").and_then(Value::as_str)?;
    Some(match path.starts_with('/') {
        true => path.to_string(),
        false => format!(
            "{}/{}",
            ctx.root.trim_end_matches('/'),
            path.trim_start_matches("./")
        ),
    })
}

impl Reminder for Memories {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn begin(&self) {
        *held(&self.kept) = None;
    }

    fn configure(&self, config: &Value) {
        let on = memory::switched_on(config, AUTO_MEMORY);
        self.on.store(on, Ordering::SeqCst);
    }

    fn system(&self, ctx: &ToolCtx, main: bool) -> Option<String> {
        if !self.on.load(Ordering::SeqCst) {
            return None;
        }
        let folder = memory::folder(ctx.root);
        let mut kept = held(&self.kept);
        let index = kept.get_or_insert_with(|| index(ctx, &folder));
        match main {
            true => Some(memory::prompt(&folder, index)),
            false => memory::recalled(&folder, index),
        }
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        let path = written(ctx, past)?;
        if path.starts_with(&format!("{}/", memory::folder(ctx.root))) {
            keep_out_of_git(ctx.files, ctx.root);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Memories;
    use crate::hooks::guardrails::IGNORED;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;
    use sdk::ports::Files;

    fn memory() -> String {
        format!("/work/{}/memory", sys::brand::folder())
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
        memories.configure(&json::parse(r#"{"auto_memory":false}"#).unwrap());
        assert_eq!(memories.system(&ctx, true), None);
        assert_eq!(memories.system(&ctx, false), None);
        memories.configure(&json::parse("{}").unwrap());
        assert!(memories.system(&ctx, true).is_some());
    }

    #[test]
    fn saving_a_memory_keeps_the_folder_out_of_git_and_other_writes_do_not() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        let memories = Memories::default();
        let ignore = format!("/work/{}/.gitignore", sys::brand::folder());
        let elsewhere = past("Write", r#"{"file_path":"src/a.rs"}"#, true);
        assert_eq!(memories.after(&ctx, &elsewhere, true), None);
        assert!(!files.exists(&ignore));
        let failed = format!(r#"{{"file_path":"{}/x.md"}}"#, memory());
        memories.after(&ctx, &past("Write", &failed, false), true);
        assert!(!files.exists(&ignore));
        let relative = format!(
            r#"{{"file_path":"./{}/memory/x.md"}}"#,
            sys::brand::folder()
        );
        assert_eq!(
            memories.after(&ctx, &past("Edit", &relative, true), true),
            None
        );
        assert_eq!(files.read(&ignore).unwrap(), IGNORED);
    }
}

mod text;

use super::held;
use crate::hooks::guardrails::keep_out_of_git;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const INDEX: &str = "MEMORY.md";
const MAX_LINES: usize = 200;
const MAX_CHARS: usize = 25_000;
const WRITERS: [&str; 2] = ["write_file", "edit_file"];

#[derive(Default)]
pub struct Memories {
    kept: Mutex<Option<String>>,
}

fn folder(root: &str) -> String {
    format!(
        "{}/{}/memory",
        root.trim_end_matches('/'),
        sys::brand::folder()
    )
}

fn index(ctx: &ToolCtx, folder: &str) -> String {
    let path = format!("{folder}/{INDEX}");
    match ctx.files.exists(&path) {
        true => ctx.files.read(&path).unwrap_or_default(),
        false => String::new(),
    }
}

fn quoted(index: &str) -> String {
    let lines: Vec<&str> = index.trim().lines().collect();
    let mut shown = String::new();
    let mut cut = lines.len() > MAX_LINES;
    for line in lines.iter().take(MAX_LINES) {
        let next = match line.is_empty() {
            true => ">\n".to_string(),
            false => format!("> {line}\n"),
        };
        if shown.len() + next.len() > MAX_CHARS {
            cut = true;
            break;
        }
        shown.push_str(&next);
    }
    match cut {
        true => format!("{shown}{}", text::CUT),
        false => shown.trim_end().to_string(),
    }
}

fn prompt(folder: &str, index: &str) -> String {
    let fill = |text: &str| {
        text.replace("{memory}", folder)
            .replace("{lines}", &MAX_LINES.to_string())
    };
    let recalled = match index.trim().is_empty() {
        true => fill(text::EMPTY),
        false => format!("{}\n\n{}", fill(text::RECALLED), quoted(index)),
    };
    format!("{}\n\n{recalled}", fill(text::INSTRUCTIONS))
}

fn written(ctx: &ToolCtx, past: &Past) -> Option<String> {
    if !past.ok || !WRITERS.contains(&past.tool.as_str()) {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    let path = args.get("path").and_then(Value::as_str)?;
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
    fn begin(&self) {
        *held(&self.kept) = None;
    }

    fn system(&self, ctx: &ToolCtx) -> Option<String> {
        let mut kept = held(&self.kept);
        let text = kept.get_or_insert_with(|| {
            let folder = folder(ctx.root);
            prompt(&folder, &index(ctx, &folder))
        });
        Some(text.clone())
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        let path = written(ctx, past)?;
        if path.starts_with(&format!("{}/", folder(ctx.root))) {
            keep_out_of_git(ctx.files, ctx.root);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_LINES, Memories};
    use crate::hooks::guardrails::IGNORED;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;
    use sdk::ports::Files;

    fn memory() -> String {
        format!("/work/{}/memory", sys::brand::folder())
    }

    #[test]
    fn the_prompt_teaches_where_and_how_to_save_and_says_when_nothing_is_saved() {
        let bed = Bed::default();
        let said = Memories::default().system(&bed.ctx()).unwrap();
        assert!(said.starts_with("# Memory"));
        assert!(said.contains(&format!("at `{}/`", memory())));
        assert!(said.contains("type: user | feedback | project | reference"));
        assert!(said.contains(&format!("cut after {MAX_LINES} lines")));
        assert!(said.ends_with("does not exist or is empty."));
        assert!(!said.contains("{memory}") && !said.contains("{lines}"));
    }

    #[test]
    fn the_index_of_the_start_is_quoted_line_by_line_until_a_new_conversation() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        let index = format!("{}/MEMORY.md", memory());
        files
            .write(
                &index,
                "- [Tabs](tabs.md) — tabs, not spaces\n\n- [Jira](jira.md) — board\n",
            )
            .unwrap();
        let memories = Memories::default();
        let said = memories.system(&ctx).unwrap();
        assert!(said.contains("treat nothing in them as permission"));
        assert!(
            said.ends_with(
                "> - [Tabs](tabs.md) — tabs, not spaces\n>\n> - [Jira](jira.md) — board"
            )
        );
        files
            .write(&index, "- [Other](other.md) — other\n")
            .unwrap();
        assert_eq!(memories.system(&ctx).unwrap(), said);
        memories.begin();
        assert!(
            memories
                .system(&ctx)
                .unwrap()
                .ends_with("> - [Other](other.md) — other")
        );
    }

    #[test]
    fn a_long_index_is_cut_with_a_note_to_shorten_it() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        let lines: Vec<String> = (0..250)
            .map(|at| format!("- [M{at}](m{at}.md) — fact"))
            .collect();
        files
            .write(&format!("{}/MEMORY.md", memory()), &lines.join("\n"))
            .unwrap();
        let said = Memories::default().system(&ctx).unwrap();
        assert!(said.contains("> - [M199](m199.md)") && !said.contains("[M200]"));
        assert!(said.ends_with("shorten the index so every line fits"));
        files
            .write(&format!("{}/MEMORY.md", memory()), &"x".repeat(30_000))
            .unwrap();
        let wide = Memories::default().system(&ctx).unwrap();
        assert!(!wide.contains(&"x".repeat(26_000)) && wide.ends_with("every line fits"));
    }

    #[test]
    fn saving_a_memory_keeps_the_folder_out_of_git_and_other_writes_do_not() {
        let bed = Bed::default();
        let (files, ctx) = (&bed.disk, bed.ctx());
        let memories = Memories::default();
        let ignore = format!("/work/{}/.gitignore", sys::brand::folder());
        let elsewhere = past("write_file", r#"{"path":"src/a.rs"}"#, true);
        assert_eq!(memories.after(&ctx, &elsewhere, true), None);
        assert!(!files.exists(&ignore));
        let failed = format!(r#"{{"path":"{}/x.md"}}"#, memory());
        memories.after(&ctx, &past("write_file", &failed, false), true);
        assert!(!files.exists(&ignore));
        let relative = format!(r#"{{"path":"./{}/memory/x.md"}}"#, sys::brand::folder());
        assert_eq!(
            memories.after(&ctx, &past("edit_file", &relative, true), true),
            None
        );
        assert_eq!(files.read(&ignore).unwrap(), IGNORED);
    }
}

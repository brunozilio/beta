use super::held;
use json::Value;
use sdk::ports::Files;
use sdk::{Past, Reminder, ToolCtx};
use std::collections::BTreeMap;
use std::sync::Mutex;

const WATCHED: [&str; 3] = ["Read", "Write", "Edit"];

#[derive(Default)]
pub struct Changed {
    seen: Mutex<BTreeMap<String, u64>>,
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub(super) fn absolute(root: &str, path: &str) -> String {
    match path.starts_with('/') {
        true => path.to_string(),
        false => format!(
            "{}/{}",
            root.trim_end_matches('/'),
            path.trim_start_matches("./")
        ),
    }
}

fn touched(past: &Past) -> Option<String> {
    if !past.ok || !WATCHED.contains(&past.tool.as_str()) {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    args.get("file_path")
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn said(moved: &[String], gone: &[String]) -> Option<String> {
    let mut lines = Vec::new();
    if !moved.is_empty() {
        lines.push(format!(
            "These files changed on disk since you last read or wrote them, by the person, a command or another program: {}. Read them again before you edit them or rely on what you remember of them; the change was deliberate, so do not undo it.",
            moved.join(", ")
        ));
    }
    if !gone.is_empty() {
        lines.push(format!(
            "These files you read are no longer there: {}.",
            gone.join(", ")
        ));
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

impl Changed {
    fn compare(&self, files: &dyn Files) -> Option<String> {
        let mut seen = held(&self.seen);
        let mut moved = Vec::new();
        let mut gone = Vec::new();
        for (path, print) in seen.iter_mut() {
            match files.read(path) {
                Ok(text) if fingerprint(&text) == *print => {}
                Ok(text) => {
                    *print = fingerprint(&text);
                    moved.push(path.clone());
                }
                Err(_) => gone.push(path.clone()),
            }
        }
        for path in &gone {
            seen.remove(path);
        }
        said(&moved, &gone)
    }
}

impl Reminder for Changed {
    fn name(&self) -> &'static str {
        "files"
    }

    fn begin(&self) {
        held(&self.seen).clear();
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        self.compare(ctx.files)
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        let path = absolute(ctx.root, &touched(past)?);
        if let Ok(text) = ctx.files.read(&path) {
            held(&self.seen).insert(path, fingerprint(&text));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::Changed;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;
    use sdk::ports::Files;

    #[test]
    fn a_file_read_then_changed_outside_is_named_once_and_a_removed_one_is_dropped() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        bed.disk.write("/work/a.rs", "one").unwrap();
        bed.disk.write("/work/b.rs", "two").unwrap();
        let changed = Changed::default();
        changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, true), false);
        changed.after(
            &ctx,
            &past("Edit", r#"{"file_path":"/work/b.rs"}"#, true),
            true,
        );
        changed.after(&ctx, &past("Grep", r#"{"file_path":"c.rs"}"#, true), true);
        assert_eq!(changed.message(&ctx, false), None);
        bed.disk.write("/work/a.rs", "uno").unwrap();
        let said = changed.message(&ctx, false).unwrap();
        assert!(said.contains("/work/a.rs") && !said.contains("b.rs"));
        assert_eq!(changed.message(&ctx, false), None);
        bed.disk.remove("/work/b.rs").unwrap();
        let said = changed.message(&ctx, false).unwrap();
        assert!(said.contains("no longer there: /work/b.rs"));
        assert_eq!(changed.message(&ctx, false), None);
    }

    #[test]
    fn a_failed_call_and_a_new_conversation_forget_the_files() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        bed.disk.write("/work/a.rs", "one").unwrap();
        let changed = Changed::default();
        changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, false), true);
        bed.disk.write("/work/a.rs", "uno").unwrap();
        assert_eq!(changed.message(&ctx, false), None);
        changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, true), true);
        changed.begin();
        bed.disk.write("/work/a.rs", "eins").unwrap();
        assert_eq!(changed.message(&ctx, false), None);
    }
}

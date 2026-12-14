use super::held;
use super::hooked::{AFTER, Group, PROMPT, Reminded, START, context, done};
use json::Value;
use sdk::ports::Files;
use sdk::{Past, ToolCtx};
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
            "These files changed on disk since you last read or wrote them, by something other than your own edits: the person, a command, another session or a git operation such as a merge, a rebase or a release commit: {}. Read them again before you edit them or rely on what you remember of them, and do not undo the change. You do not know who made it: never tell the person they changed a file unless they said so.",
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

impl Changed {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("files", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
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
mod tests;

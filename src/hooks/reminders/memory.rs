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
mod tests;

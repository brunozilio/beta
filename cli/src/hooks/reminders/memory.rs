use super::held;
use super::hooked::{AFTER, Group, Reminded, START, SYSTEM, Settings, appended, context, done};
use crate::hooks::guardrails::keep_out_of_git;
use crate::memory::{self, AUTO_MEMORY, INDEX};
use crate::tools::within;
use json::Value;
use sdk::{Past, ToolCtx};
use std::sync::Mutex;

const WRITERS: [&str; 2] = ["Write", "Edit"];

#[derive(Default)]
pub struct Memories {
    settings: Settings,
    kept: Mutex<Option<String>>,
}

fn index(ctx: &ToolCtx, folder: &str) -> String {
    let path = format!("{folder}/{INDEX}");
    let real = ctx
        .files
        .exists(&path)
        .then(|| within(ctx.files, &ctx.real_root(), &path));
    let text = real.flatten().map(|real| ctx.files.read(&real));
    text.and_then(Result::ok).unwrap_or_default()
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

impl Memories {
    pub(super) fn reminded(self) -> Reminded {
        let settings = self.settings.clone();
        Group::sharing("memory", self, settings)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .on(SYSTEM, |me, ctx, event| {
                appended(event, me.system(ctx.tools, ctx.main))
            })
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
    }

    fn begin(&self) {
        *held(&self.kept) = None;
    }

    fn system(&self, ctx: &ToolCtx, main: bool) -> Option<String> {
        if !memory::on(self.settings.get(AUTO_MEMORY).as_ref()) {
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

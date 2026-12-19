use super::held;
use super::hooked::{AFTER, Group, PROMPT, Reminded, START, context, done};
use json::Value;
use sdk::{Past, ToolCtx};
use std::sync::Mutex;

const PUSHED: &str = "You pushed to a remote, which may start CI: tests, a release, a deploy. Before you say the work is done, find the runs this push started (`gh run list --commit <sha>`, or `--branch <branch>` and the tag) and follow each to its end, with a Monitor on `gh run watch <id> --exit-status` when it takes minutes. Read a failure with `gh run view <id> --log-failed`, and call a job still queued after a few minutes stuck (often a runner label that no longer exists). If the repository has no CI or you cannot check it, say so plainly instead of saying it will run.";

#[derive(Default)]
pub struct Pushed {
    told: Mutex<bool>,
}

impl Pushed {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("pushed", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .on(AFTER, |me, ctx, event| {
                let (past, text) = done(event)?;
                context(me.output(ctx.tools, past, text, ctx.main))
            })
            .done()
    }

    fn begin(&self) {
        *held(&self.told) = false;
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        *held(&self.told) = false;
        None
    }

    fn output(&self, _ctx: &ToolCtx, past: &Past, text: &str, main: bool) -> Option<String> {
        if !main || !past.ok || past.tool != "Bash" {
            return None;
        }
        let args = json::parse(&past.args).ok()?;
        let command = args.get("command").and_then(Value::as_str)?;
        if !command.contains("git push") && !summary(text) {
            return None;
        }
        let mut told = held(&self.told);
        if *told {
            return None;
        }
        *told = true;
        Some(PUSHED.to_string())
    }
}

fn summary(text: &str) -> bool {
    let mut lines = text.lines();
    let remote = lines.by_ref().any(|line| {
        line.strip_prefix("To ")
            .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
    });
    remote && lines.any(|line| line.contains(" -> "))
}

#[cfg(test)]
mod tests;

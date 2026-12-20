use super::hooked::{Group, PROMPT, Reminded, context, first};
use crate::tools::bash::READ_GIT;
use sdk::ToolCtx;
use sdk::ports::Shell;
use sdk::price::day;

const GIT_WAIT_MS: u64 = 10_000;
const GIT_LINES: usize = 40;

pub struct Context {
    pub os: String,
    pub arch: String,
}

fn git(shell: &dyn Shell, root: &str, command: &str) -> Option<String> {
    let output = shell.run_with(command, root, GIT_WAIT_MS, &READ_GIT).ok()?;
    let lines: Vec<&str> = output.text.lines().take(GIT_LINES).collect();
    (output.status == 0).then(|| lines.join("\n"))
}

impl Context {
    fn describe(&self, ctx: &ToolCtx) -> String {
        let mut text = format!(
            "Context of this session, gathered by the harness when it began:\n- Today is {}.\n- The workspace is {} on {} ({}).",
            day(ctx.clock.now_ms()),
            ctx.root,
            self.os,
            self.arch
        );
        let checkout = ctx.files.exists(&format!("{}/.git", ctx.root));
        let status = checkout.then(|| git(ctx.shell, ctx.root, "git status --short --branch"));
        let log = checkout.then(|| git(ctx.shell, ctx.root, "git log --oneline -5"));
        match (status.flatten(), log.flatten()) {
            (Some(status), Some(log)) => text.push_str(&format!(
                "\n- Git, as it was when the session began; it does not update:\n{status}\nRecent commits:\n{log}"
            )),
            _ => text.push_str("\n- The workspace itself is not a git checkout; the repositories may be in its folders."),
        }
        text.push_str("\nDo not repeat this context back to the person.");
        text
    }
}

impl Context {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("context", self)
            .main(PROMPT, |me, ctx, _| {
                context(me.message(ctx.tools, first(ctx)))
            })
            .done()
    }

    fn message(&self, ctx: &ToolCtx, first: bool) -> Option<String> {
        first.then(|| self.describe(ctx))
    }
}

#[cfg(test)]
mod tests;

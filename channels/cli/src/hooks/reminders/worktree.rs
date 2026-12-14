use super::hooked::{
    AFTER, Group, PROMPT, Reminded, START, SYSTEM, Settings, Task, appended, context, done,
};
use crate::hooks::guardrails::{WORKTREE_GUARDRAIL, worktree_guardrail, worktrees};
use sdk::{Past, ToolCtx};

const LIST: &str = ".frozen";
const README: &str = "README.md";
const WORK: [&str; 4] = ["Bash", "Monitor", "Edit", "Write"];

const RULE: &str = "Worktrees: the worktree guardrail is on, so the main checkout of each repository here ({checkouts}) is never changed. There no file is edited or written and bash runs only plain commands run: git that reads (status, log, diff, show, blame, grep, branch and tag listing, config --get and the like), git worktree, fetch, remote and submodule status or update --init --remote, gh that reads (gh api without a method, field, input or header; list, view, checks, diff and search), the read-only aws commands and plain reads (ls, cat, head, tail, wc, grep, rg, find, fd, tree, sort, cut, du, stat, diff, jq, sed -n <lines>p, which, echo, pwd and the like), joined by &&, ||, ; or |, with cd, < file and 2>&1 or a redirection to /dev/null; a write, a substitution, a variable, a subshell or another redirection is refused there, builds and tests included. Before the first change, open the task's worktree with bash in the repository: `git fetch`, then `git worktree add {worktrees}/<task id> -b <task id> origin/<integration branch>`. Then edit only inside {worktrees}/<task id>, and `cd` into it before every other command. Reading the main checkout needs no worktree, and the paths a repository lists under {key} in its {folder}/settings.json may be edited in place. Only the person can turn the guardrail off, in /config.";

pub struct Worktree {
    task: Task,
    checkouts: Vec<String>,
    settings: Settings,
}

impl Worktree {
    pub fn new(checkouts: Vec<String>) -> Worktree {
        Worktree {
            task: Task::default(),
            checkouts,
            settings: Settings::default(),
        }
    }

    pub(super) fn reminded(self) -> Reminded {
        let (settings, task) = (self.settings.clone(), self.task.clone());
        Group::sharing("worktree", self, settings)
            .tasked(task)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .on(SYSTEM, |me, ctx, event| {
                appended(event, me.system(ctx.tools, ctx.main))
            })
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .on(AFTER, |me, ctx, event| {
                context(me.after(ctx.tools, done(event)?.0, ctx.main))
            })
            .done()
    }
}

impl Worktree {
    fn explain(&self, ctx: &ToolCtx) {
        for checkout in &self.checkouts {
            crate::project::explain_worktrees(ctx.files, checkout);
        }
    }
}

fn named(text: &str) -> Option<String> {
    let marker = format!("{}/", crate::hooks::guardrails::worktrees());
    text.rmatch_indices(&marker).find_map(|(at, _)| {
        let rest = &text[at + marker.len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
            .unwrap_or(rest.len());
        let name = rest[..end].trim_end_matches('.');
        let id = name.strip_suffix(LIST).unwrap_or(name);
        (!id.is_empty() && id != README).then(|| id.to_string())
    })
}

impl Worktree {
    fn begin(&self) {
        self.task.set(None);
    }

    fn system(&self, _ctx: &ToolCtx, _main: bool) -> Option<String> {
        let guarded = worktree_guardrail(self.settings.get(WORKTREE_GUARDRAIL).as_ref());
        let on = guarded && !self.checkouts.is_empty();
        on.then(|| {
            sys::brand::fill(RULE)
                .replace("{checkouts}", &self.checkouts.join(", "))
                .replace("{worktrees}", &worktrees())
                .replace("{key}", "worktree_exceptions")
        })
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        self.explain(ctx);
        if self.task.get().is_none() {
            self.task.set(named(&format!("{}/", ctx.root)));
        }
        None
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if past.ok
            && WORK.contains(&past.tool.as_str())
            && let Some(found) = named(&past.args)
        {
            self.task.set(Some(found));
            self.explain(ctx);
        }
        None
    }
}

#[cfg(test)]
mod tests;

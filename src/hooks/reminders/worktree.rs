use super::held;
use crate::hooks::guardrails::{WORKTREE_GUARDRAIL, worktree_guardrail, worktrees};
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

const LIST: &str = ".frozen";
const README: &str = "README.md";
const WORK: [&str; 5] = [
    "bash",
    "bash_background",
    "monitor",
    "edit_file",
    "write_file",
];

const RULE: &str = "Worktrees: the worktree guardrail is on, so the main checkout of each repository here ({checkouts}) is never changed. There no file is edited or written and bash runs only plain git worktree, fetch, status, log, diff, show, rev-parse, remote, submodule status or submodule update --init --remote commands and plain reads (ls, cat, head, tail, wc, grep, rg, find, tree, sort, cut, du, stat, pwd), joined by && or |, each optionally as `git -C <path>` and with a trailing 2>&1 or 2>/dev/null; `;`, `cd`, another redirection, find -exec or -delete and any other command are refused there, builds and tests included. Before the first change, open the task's worktree with bash in the repository: `git fetch`, then `git worktree add {worktrees}/<task id> -b <task id> origin/<integration branch>`. Then edit only inside {worktrees}/<task id>, and run every other command with `folder` set to it. Reading the main checkout needs no worktree, and the paths a repository lists under {key} in its {folder}/settings.json may be edited in place. Only the person can turn the guardrail off, in /config.";

pub struct Worktree {
    task: Mutex<Option<String>>,
    checkouts: Vec<String>,
    on: AtomicBool,
}

impl Worktree {
    pub fn new(checkouts: Vec<String>) -> Worktree {
        Worktree {
            task: Mutex::new(None),
            checkouts,
            on: AtomicBool::new(true),
        }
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

impl Reminder for Worktree {
    fn name(&self) -> &'static str {
        "worktree"
    }

    fn begin(&self) {
        *held(&self.task) = None;
    }

    fn configure(&self, config: &Value) {
        let on = worktree_guardrail(config.get(WORKTREE_GUARDRAIL));
        self.on.store(on, Ordering::SeqCst);
    }

    fn system(&self, _ctx: &ToolCtx, _main: bool) -> Option<String> {
        let on = self.on.load(Ordering::SeqCst) && !self.checkouts.is_empty();
        on.then(|| {
            sys::brand::fill(RULE)
                .replace("{checkouts}", &self.checkouts.join(", "))
                .replace("{worktrees}", &worktrees())
                .replace("{key}", "worktree_exceptions")
        })
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        self.explain(ctx);
        let mut task = held(&self.task);
        if task.is_none() {
            *task = named(&format!("{}/", ctx.root));
        }
        None
    }

    fn after(&self, ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if past.ok
            && WORK.contains(&past.tool.as_str())
            && let Some(found) = named(&past.args)
        {
            *held(&self.task) = Some(found);
            self.explain(ctx);
        }
        None
    }

    fn task(&self) -> Option<String> {
        held(&self.task).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{Worktree, named};
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;

    #[test]
    fn the_rule_is_in_the_system_prompt_while_the_guardrail_holds_a_checkout() {
        let bed = Bed::default();
        let reminder = Worktree::new(vec!["/work/api".to_string(), "/work/web".to_string()]);
        let rule = reminder.system(&bed.ctx(), false).unwrap();
        assert!(rule.contains("(/work/api, /work/web) is never changed"));
        assert!(rule.contains(&sys::brand::fill(
            "git worktree add {folder}/worktrees/<task id> -b <task id>"
        )));
        assert!(rule.contains("`folder` set to it"));
        assert!(rule.contains(&sys::brand::fill(
            "worktree_exceptions in its {folder}/settings.json"
        )));
        assert!(!rule.contains('{'));
        reminder.configure(&json::parse(r#"{"worktree_guardrail":false}"#).unwrap());
        assert_eq!(reminder.system(&bed.ctx(), true), None);
        reminder.configure(&json::Value::Null);
        assert!(reminder.system(&bed.ctx(), true).is_some());
        assert_eq!(Worktree::new(Vec::new()).system(&bed.ctx(), true), None);
    }

    #[test]
    fn the_task_is_the_worktree_a_command_or_an_edit_works_in() {
        let bed = Bed::default();
        let reminder = Worktree::new(Vec::new());
        reminder.message(&bed.ctx(), true);
        assert_eq!(reminder.task(), None);
        let created = &sys::brand::fill(
            r#"{"command":"git worktree add {folder}/worktrees/ABC-1 -b ABC-1 origin/develop","folder":"/work/api"}"#,
        );
        reminder.after(&bed.ctx(), &past("bash", created, true), true);
        assert_eq!(reminder.task().as_deref(), Some("ABC-1"));
        let readme = &sys::brand::fill(r#"{"command":"cat {folder}/worktrees/README.md"}"#);
        reminder.after(&bed.ctx(), &past("bash", readme, true), true);
        assert_eq!(reminder.task().as_deref(), Some("ABC-1"));
        let read = &sys::brand::fill(
            r#"{"path":"/work/{folder}/worktrees/ABC-9/specs/changes/ABC-9.md"}"#,
        );
        reminder.after(&bed.ctx(), &past("read_file", read, true), false);
        let failed =
            &sys::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-7/src/main.rs"}"#);
        reminder.after(&bed.ctx(), &past("edit_file", failed, false), false);
        assert_eq!(reminder.task().as_deref(), Some("ABC-1"));
        let edited =
            &sys::brand::fill(r#"{"path":"/work/api/{folder}/worktrees/ABC-2/src/main.rs"}"#);
        reminder.after(&bed.ctx(), &past("edit_file", edited, true), false);
        assert_eq!(reminder.task().as_deref(), Some("ABC-2"));
        reminder.begin();
        assert_eq!(reminder.task(), None);
    }

    #[test]
    fn a_worktree_folder_a_frozen_list_or_a_bare_folder_name_their_task_or_none() {
        assert_eq!(
            named(&sys::brand::fill("/repo/{folder}/worktrees/PAY-12/")).as_deref(),
            Some("PAY-12")
        );
        assert_eq!(
            named(&sys::brand::fill(
                "cat /repo/{folder}/worktrees/PAY-12.frozen"
            ))
            .as_deref(),
            Some("PAY-12")
        );
        assert_eq!(
            named(&sys::brand::fill("ls /repo/{folder}/worktrees/")),
            None
        );
        assert_eq!(
            named(&sys::brand::fill("ls /repo/{folder}/worktrees")),
            None
        );
        assert_eq!(
            named(&sys::brand::fill(
                "cd {folder}/worktrees/A-1 && cp x {folder}/worktrees/B-2/y"
            ))
            .as_deref(),
            Some("B-2")
        );
    }
}

use super::held;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const WORKTREES: &str = ".beta/worktrees/";
const LIST: &str = ".frozen";
const WORK: [&str; 5] = [
    "bash",
    "bash_background",
    "monitor",
    "edit_file",
    "write_file",
];

#[derive(Default)]
pub struct Worktree {
    task: Mutex<Option<String>>,
}

fn named(text: &str) -> Option<String> {
    text.rmatch_indices(WORKTREES).find_map(|(at, _)| {
        let rest = &text[at + WORKTREES.len()..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
            .unwrap_or(rest.len());
        let name = rest[..end].trim_end_matches('.');
        let id = name.strip_suffix(LIST).unwrap_or(name);
        (!id.is_empty()).then(|| id.to_string())
    })
}

impl Reminder for Worktree {
    fn begin(&self) {
        *held(&self.task) = None;
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        let mut task = held(&self.task);
        if task.is_none() {
            *task = named(&format!("{}/", ctx.root));
        }
        None
    }

    fn after(&self, _ctx: &ToolCtx, past: &Past, _main: bool) -> Option<String> {
        if past.ok
            && WORK.contains(&past.tool.as_str())
            && let Some(found) = named(&past.args)
        {
            *held(&self.task) = Some(found);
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
    fn the_task_is_the_worktree_a_command_or_an_edit_works_in() {
        let bed = Bed::default();
        let reminder = Worktree::default();
        reminder.message(&bed.ctx(), true);
        assert_eq!(reminder.task(), None);
        let created = r#"{"command":"git worktree add .beta/worktrees/ABC-1 -b ABC-1 origin/develop","folder":"/work/api"}"#;
        reminder.after(&bed.ctx(), &past("bash", created, true), true);
        assert_eq!(reminder.task().as_deref(), Some("ABC-1"));
        let read = r#"{"path":"/work/.beta/worktrees/ABC-9/specs/changes/ABC-9.md"}"#;
        reminder.after(&bed.ctx(), &past("read_file", read, true), false);
        let failed = r#"{"path":"/work/api/.beta/worktrees/ABC-7/src/main.rs"}"#;
        reminder.after(&bed.ctx(), &past("edit_file", failed, false), false);
        assert_eq!(reminder.task().as_deref(), Some("ABC-1"));
        let edited = r#"{"path":"/work/api/.beta/worktrees/ABC-2/src/main.rs"}"#;
        reminder.after(&bed.ctx(), &past("edit_file", edited, true), false);
        assert_eq!(reminder.task().as_deref(), Some("ABC-2"));
        reminder.begin();
        assert_eq!(reminder.task(), None);
    }

    #[test]
    fn a_worktree_folder_a_frozen_list_or_a_bare_folder_name_their_task_or_none() {
        assert_eq!(
            named("/repo/.beta/worktrees/PAY-12/").as_deref(),
            Some("PAY-12")
        );
        assert_eq!(
            named("cat /repo/.beta/worktrees/PAY-12.frozen").as_deref(),
            Some("PAY-12")
        );
        assert_eq!(named("ls /repo/.beta/worktrees/"), None);
        assert_eq!(named("ls /repo/.beta/worktrees"), None);
        assert_eq!(
            named("cd .beta/worktrees/A-1 && cp x .beta/worktrees/B-2/y").as_deref(),
            Some("B-2")
        );
    }
}

use sdk::ports::Shell;
use sdk::{Reminder, ToolCtx};

const GIT_WAIT_MS: u64 = 10_000;
const GIT_LINES: usize = 40;
const DAY_MS: i64 = 86_400_000;

pub struct Context {
    pub os: String,
    pub arch: String,
}

fn date(now_ms: i64) -> String {
    let days = now_ms.div_euclid(DAY_MS) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days - era * 146_097;
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn git(shell: &dyn Shell, root: &str, command: &str) -> Option<String> {
    let output = shell.run(command, root, GIT_WAIT_MS).ok()?;
    let lines: Vec<&str> = output.text.lines().take(GIT_LINES).collect();
    (output.status == 0).then(|| lines.join("\n"))
}

impl Context {
    fn describe(&self, ctx: &ToolCtx) -> String {
        let mut text = format!(
            "Context of this session, gathered by the harness when it began:\n- Today is {}.\n- The workspace is {} on {} ({}).",
            date(ctx.clock.now_ms()),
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

impl Reminder for Context {
    fn message(&self, ctx: &ToolCtx, first: bool) -> Option<String> {
        first.then(|| self.describe(ctx))
    }
}

#[cfg(test)]
mod tests {
    use super::{Context, DAY_MS, date};
    use crate::hooks::reminders::testing::Bed;
    use sdk::Reminder;
    use sdk::ports::Files;

    fn context() -> Context {
        Context {
            os: "macos".to_string(),
            arch: "aarch64".to_string(),
        }
    }

    #[test]
    fn a_date_is_read_from_the_clock_in_utc() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_700_000_000_123), "2023-11-14");
        assert_eq!(date(951_782_400_000), "2000-02-29");
        assert_eq!(date(-DAY_MS), "1969-12-31");
    }

    #[test]
    fn only_the_first_message_carries_the_context() {
        let bed = Bed::default();
        assert!(context().message(&bed.ctx(), true).is_some());
        assert_eq!(context().message(&bed.ctx(), false), None);
    }

    #[test]
    fn the_context_names_the_place_and_the_git_state_or_its_absence() {
        let bed = Bed::default();
        let said = |bed: &Bed| context().message(&bed.ctx(), true).unwrap();
        assert!(said(&bed).contains("not a git checkout"));
        assert!(bed.disk.commands().is_empty());
        bed.disk
            .write("/work/.git", "gitdir: /repo/.git/worktrees/work")
            .unwrap();
        bed.disk.output(0, "## main\n M src/a.rs\n");
        bed.disk.output(0, "abc123 feat: one\n");
        let text = said(&bed);
        assert!(text.contains("Today is ") && text.contains("/work on macos (aarch64)"));
        assert!(text.contains("## main") && text.contains("abc123 feat: one"));
        bed.disk.output(128, "fatal: not a git repository");
        bed.disk.output(128, "fatal: not a git repository");
        assert!(said(&bed).contains("not a git checkout"));
    }
}

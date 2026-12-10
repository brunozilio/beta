use sdk::ports::{Files, Shell};
use std::collections::BTreeMap;

const TODO_TOOL: &str = "todo_write";
const TODO_IDLE: usize = 10;
const LONG_EVERY: usize = 40;
const GIT_WAIT_MS: u64 = 10_000;
const GIT_LINES: usize = 40;
const WATCHED: [&str; 3] = ["read_file", "write_file", "edit_file"];
const DAY_MS: i64 = 86_400_000;

const TODO: &str = "The todo list has not changed in the last 10 tool calls. If the work moved on, update it with todo_write; if the list no longer fits the task, replace it. Do not mention this note to the person.";

const LONG: &str = "This note comes from the harness, to prompt a short check before you go on; it is not a finding about this session.

The longer a session runs, the more each step is shaped by the steps before it. A small assumption accepted early can quietly become the ground everything else stands on.

Before you go on, check: is what you are doing still what the person asked for, and is it still inside the spec of the task? Did each claim you made come from something you ran or read, rather than from what you expected? Is anything you said is done actually verified?

Let the check change your next step only as much as it should, which may be not at all. Do not mention this note to the person.";

#[derive(Debug, Default)]
pub struct Watch {
    files: BTreeMap<String, u64>,
    todo_used: bool,
    todo_idle: usize,
    turns: usize,
}

fn fingerprint(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn absolute(root: &str, path: &str) -> String {
    match path.starts_with('/') {
        true => path.to_string(),
        false => format!(
            "{}/{}",
            root.trim_end_matches('/'),
            path.trim_start_matches("./")
        ),
    }
}

impl Watch {
    pub fn clear(&mut self) {
        *self = Watch::default();
    }

    pub fn ran(&mut self, files: &dyn Files, root: &str, tool: &str, path: Option<&str>) {
        if WATCHED.contains(&tool)
            && let Some(path) = path
        {
            let path = absolute(root, path);
            if let Ok(text) = files.read(&path) {
                self.files.insert(path, fingerprint(&text));
            }
        }
    }

    pub fn step(&mut self, tool: &str) -> Option<String> {
        if tool == TODO_TOOL {
            self.todo_used = true;
            self.todo_idle = 0;
            return None;
        }
        if !self.todo_used {
            return None;
        }
        self.todo_idle += 1;
        if self.todo_idle < TODO_IDLE {
            return None;
        }
        self.todo_idle = 0;
        Some(TODO.to_string())
    }

    pub fn changed(&mut self, files: &dyn Files) -> Option<String> {
        let mut moved = Vec::new();
        let mut gone = Vec::new();
        for (path, seen) in &mut self.files {
            match files.read(path) {
                Ok(text) if fingerprint(&text) == *seen => {}
                Ok(text) => {
                    *seen = fingerprint(&text);
                    moved.push(path.clone());
                }
                Err(_) => gone.push(path.clone()),
            }
        }
        for path in &gone {
            self.files.remove(path);
        }
        if moved.is_empty() && gone.is_empty() {
            return None;
        }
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
        Some(lines.join("\n"))
    }

    pub fn turn(&mut self) -> Option<String> {
        self.turns += 1;
        self.turns
            .is_multiple_of(LONG_EVERY)
            .then(|| LONG.to_string())
    }
}

pub fn date(now_ms: i64) -> String {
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

pub struct Place<'a> {
    pub root: &'a str,
    pub os: &'a str,
    pub arch: &'a str,
    pub now_ms: i64,
}

pub fn context(files: &dyn Files, shell: &dyn Shell, place: &Place) -> String {
    let mut text = format!(
        "Context of this session, gathered by the harness when it began:\n- Today is {}.\n- The workspace is {} on {} ({}).",
        date(place.now_ms),
        place.root,
        place.os,
        place.arch
    );
    let checkout = files.exists(&format!("{}/.git", place.root));
    let status = checkout.then(|| git(shell, place.root, "git status --short --branch"));
    let log = checkout.then(|| git(shell, place.root, "git log --oneline -5"));
    match (status.flatten(), log.flatten()) {
        (Some(status), Some(log)) => text.push_str(&format!(
            "\n- Git, as it was when the session began; it does not update:\n{status}\nRecent commits:\n{log}"
        )),
        _ => text.push_str("\n- The workspace itself is not a git checkout; the repositories may be in its folders."),
    }
    text.push_str("\nDo not repeat this context back to the person.");
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::Memory;

    #[test]
    fn a_date_is_read_from_the_clock_in_utc() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_700_000_000_123), "2023-11-14");
        assert_eq!(date(951_782_400_000), "2000-02-29");
        assert_eq!(date(-DAY_MS), "1969-12-31");
    }

    #[test]
    fn a_file_read_then_changed_outside_is_named_once_and_a_removed_one_is_dropped() {
        let files = Memory::default();
        files.write("/work/a.rs", "one").unwrap();
        files.write("/work/b.rs", "two").unwrap();
        let mut watch = Watch::default();
        watch.ran(&files, "/work", "read_file", Some("a.rs"));
        watch.ran(&files, "/work", "edit_file", Some("/work/b.rs"));
        watch.ran(&files, "/work", "grep", Some("c.rs"));
        assert_eq!(watch.changed(&files), None);
        files.write("/work/a.rs", "uno").unwrap();
        let said = watch.changed(&files).unwrap();
        assert!(said.contains("/work/a.rs") && !said.contains("b.rs"));
        assert_eq!(watch.changed(&files), None);
        files.remove("/work/b.rs").unwrap();
        assert!(
            watch
                .changed(&files)
                .unwrap()
                .contains("no longer there: /work/b.rs")
        );
        assert_eq!(watch.changed(&files), None);
    }

    #[test]
    fn an_idle_todo_list_is_brought_up_every_ten_steps_only_once_it_was_used() {
        let mut watch = Watch::default();
        assert!((0..20).all(|_| watch.step("bash").is_none()));
        assert_eq!(watch.step(TODO_TOOL), None);
        let said: Vec<bool> = (0..20).map(|_| watch.step("bash").is_some()).collect();
        assert_eq!(said.iter().filter(|said| **said).count(), 2);
        assert!(said[9] && said[19]);
    }

    #[test]
    fn a_long_session_gets_the_check_every_forty_turns() {
        let mut watch = Watch::default();
        let checks = (0..80).filter_map(|_| watch.turn()).count();
        assert_eq!(checks, 2);
        watch.clear();
        assert!((0..39).all(|_| watch.turn().is_none()));
    }

    #[test]
    fn the_context_names_the_date_the_place_and_the_git_state_or_its_absence() {
        let shell = Memory::default();
        let place = Place {
            root: "/work",
            os: "macos",
            arch: "aarch64",
            now_ms: 0,
        };
        assert!(context(&shell, &shell, &place).contains("not a git checkout"));
        assert!(shell.commands().is_empty());
        shell
            .write("/work/.git", "gitdir: /repo/.git/worktrees/work")
            .unwrap();
        shell.output(0, "## main\n M src/a.rs\n");
        shell.output(0, "abc123 feat: one\n");
        let said = context(&shell, &shell, &place);
        assert!(said.contains("1970-01-01") && said.contains("/work on macos"));
        assert!(said.contains("## main") && said.contains("abc123 feat: one"));
        shell.output(128, "fatal: not a git repository");
        shell.output(128, "fatal: not a git repository");
        assert!(context(&shell, &shell, &place).contains("not a git checkout"));
    }
}

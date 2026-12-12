use super::held;
use json::Value;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::Mutex;

const FILTERS: [&str; 14] = [
    "tail", "head", "grep", "sed", "awk", "cut", "sort", "uniq", "wc", "tee", "less", "more", "jq",
    "tr",
];
const CHECKS: [&str; 16] = [
    "test",
    "check",
    "build",
    "lint",
    "clippy",
    "tsc",
    "typecheck",
    "make",
    "pytest",
    "vitest",
    "jest",
    "mvn",
    "gradle",
    "compile",
    "vet",
    "cargo",
];
const KEEPS_STATUS: [&str; 2] = ["pipefail", "PIPESTATUS"];
const SHELLS: [&str; 5] = ["sh:", "bash:", "zsh:", "/bin/sh:", "/bin/bash:"];
const SYNTAX: [&str; 6] = [
    "syntax error",
    "unexpected eof",
    "unexpected end of file",
    "unterminated quoted string",
    "unmatched",
    "bad substitution",
];
const NO_REPOSITORY: &str = "not a git repository";

const MASKED: &str = "That command pipes a check into a filter, and `sh` runs without pipefail: the exit status you got is the filter's, so a failed check still reads as success. Look for the failure in the output, or run the check alone (`cmd > out.log 2>&1; echo exit=$?`, then read the log) before you say it passed.";
const UNPARSED: &str = "The shell could not parse that command. Do not add another layer of escaping: write the script to a file with write_file and run the file, or pass the text through a quoted heredoc (`<<'EOF'`).";

#[derive(Default)]
struct State {
    absent: Vec<String>,
    masked: bool,
}

#[derive(Default)]
pub struct Shell {
    state: Mutex<State>,
}

impl Reminder for Shell {
    fn name(&self) -> &'static str {
        "shell"
    }

    fn begin(&self) {
        *held(&self.state) = State::default();
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        held(&self.state).masked = false;
        None
    }

    fn output(&self, _ctx: &ToolCtx, past: &Past, text: &str, _main: bool) -> Option<String> {
        let command = command(past)?;
        if !past.ok {
            return self.failed(text);
        }
        let mut state = held(&self.state);
        if state.masked || !masked(&command) {
            return None;
        }
        state.masked = true;
        Some(MASKED.to_string())
    }
}

impl Shell {
    fn failed(&self, text: &str) -> Option<String> {
        let lower = text.to_lowercase();
        if lower.lines().any(unparsed) {
            return Some(UNPARSED.to_string());
        }
        let missing = missing(&lower)?;
        let mut state = held(&self.state);
        if state.absent.contains(&missing) {
            return Some(format!(
                "You already found that `{missing}` is not available here and checked again. Stop looking for it in this task: use what is here, and say it is missing if the task needs it."
            ));
        }
        state.absent.push(missing.clone());
        Some(format!(
            "`{missing}` is not available here. Do not check for it again in this task: use a tool that is here, and say it is missing if the task needs it."
        ))
    }
}

fn command(past: &Past) -> Option<String> {
    if past.tool != "bash" {
        return None;
    }
    let args = json::parse(&past.args).ok()?;
    let command = args.get("command").and_then(Value::as_str)?;
    Some(command.to_string())
}

fn masked(command: &str) -> bool {
    if KEEPS_STATUS.iter().any(|keep| command.contains(keep)) {
        return false;
    }
    let single = command.replace("||", " ");
    let stages: Vec<&str> = single.split('|').map(str::trim).collect();
    let [first, .., last] = stages.as_slice() else {
        return false;
    };
    let filter = last.split_whitespace().next().unwrap_or_default();
    FILTERS.contains(&filter) && CHECKS.iter().any(|check| first.contains(check))
}

fn unparsed(line: &str) -> bool {
    let line = line.trim_start();
    SHELLS.iter().any(|shell| line.starts_with(shell))
        && SYNTAX.iter().any(|sign| line.contains(sign))
}

fn missing(lower: &str) -> Option<String> {
    if lower.contains(NO_REPOSITORY) {
        return Some("git repository".to_string());
    }
    lower.lines().find_map(not_found)
}

fn not_found(line: &str) -> Option<String> {
    if let Some((_, name)) = line.split_once("command not found: ") {
        return named(name);
    }
    let head = line
        .strip_suffix(": command not found")
        .or_else(|| line.strip_suffix(": not found"))?;
    named(head.rsplit(": ").next()?)
}

fn named(name: &str) -> Option<String> {
    let name = name.trim();
    let plain = !name.is_empty() && !name.contains(char::is_whitespace);
    plain.then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::Shell;
    use crate::hooks::reminders::testing::{Bed, past};
    use sdk::Reminder;

    fn bash(command: &str) -> String {
        format!(r#"{{"command":"{command}"}}"#)
    }

    #[test]
    fn a_check_piped_into_a_filter_is_flagged_once_per_message() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let shell = Shell::default();
        let piped = past("bash", &bash("cargo test 2>&1 | tail -20"), true);
        let note = shell.output(&ctx, &piped, "ok", true).unwrap();
        assert!(note.contains("pipefail"));
        assert_eq!(shell.output(&ctx, &piped, "ok", true), None);
        shell.message(&ctx, false);
        assert!(shell.output(&ctx, &piped, "ok", false).is_some());
    }

    #[test]
    fn pipes_that_hide_no_check_are_left_alone() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let shell = Shell::default();
        for command in [
            "grep -rn foo src | head",
            "cargo test",
            "set -o pipefail; npm test | tail",
            "make check || echo failed",
            "npm run build | node report.js",
        ] {
            let call = past("bash", &bash(command), true);
            assert_eq!(shell.output(&ctx, &call, "", true), None, "{command}");
        }
        let read = past("read_file", &bash("cargo test | tail"), true);
        assert_eq!(shell.output(&ctx, &read, "", true), None);
    }

    #[test]
    fn a_command_the_shell_cannot_parse_asks_for_a_script_file() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let failed = past("bash", r#"{"command":"echo \"it's"}"#, false);
        let text = "sh: 1: Syntax error: Unterminated quoted string";
        let note = Shell::default().output(&ctx, &failed, text, true).unwrap();
        assert!(note.contains("write_file"));
    }

    #[test]
    fn a_missing_program_is_named_and_a_second_check_is_called_out() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let shell = Shell::default();
        let call = past("bash", &bash("rg foo"), false);
        let first = shell
            .output(&ctx, &call, "sh: 1: rg: not found", true)
            .unwrap();
        assert!(first.contains("`rg` is not available"));
        let again = shell
            .output(&ctx, &call, "bash: rg: command not found", false)
            .unwrap();
        assert!(again.contains("already found that `rg`"));
        let zsh = shell.output(&ctx, &call, "zsh: command not found: fd", true);
        assert!(zsh.unwrap().contains("`fd` is not available"));
    }

    #[test]
    fn a_workspace_outside_git_is_remembered_until_the_session_starts_again() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let shell = Shell::default();
        let call = past("bash", &bash("git status"), false);
        let text = "fatal: not a git repository (or any of the parent directories): .git";
        assert!(
            shell
                .output(&ctx, &call, text, true)
                .unwrap()
                .contains("Do not check")
        );
        assert!(
            shell
                .output(&ctx, &call, text, true)
                .unwrap()
                .contains("already")
        );
        shell.begin();
        assert!(
            shell
                .output(&ctx, &call, text, true)
                .unwrap()
                .contains("Do not check")
        );
    }

    #[test]
    fn a_syntax_error_from_another_program_is_not_the_shell() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let call = past("bash", &bash("psql -f q.sql"), false);
        let text = "ERROR:  syntax error at or near \"FROM\"";
        assert_eq!(Shell::default().output(&ctx, &call, text, true), None);
    }

    #[test]
    fn a_plain_failure_says_nothing() {
        let bed = Bed::default();
        let ctx = bed.ctx();
        let call = past("bash", &bash("cargo test"), false);
        let text = "test result: FAILED. 1 passed; 1 failed";
        assert_eq!(Shell::default().output(&ctx, &call, text, true), None);
    }
}

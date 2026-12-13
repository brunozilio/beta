use super::Shell;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;

fn bash(command: &str) -> String {
    format!(r#"{{"command":"{command}"}}"#)
}

#[test]
fn a_passing_command_gets_no_note() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let piped = past("Bash", &bash("cargo test 2>&1 | tail -20"), true);
    assert_eq!(Shell::default().output(&ctx, &piped, "ok", true), None);
}

#[test]
fn a_command_the_shell_cannot_parse_asks_for_a_script_file() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let failed = past("Bash", r#"{"command":"echo \"it's"}"#, false);
    let text = "sh: 1: Syntax error: Unterminated quoted string";
    let note = Shell::default().output(&ctx, &failed, text, true).unwrap();
    assert!(note.contains("Write"));
}

#[test]
fn a_missing_program_is_named_and_a_second_check_is_called_out() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let shell = Shell::default();
    let call = past("Bash", &bash("rg foo"), false);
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
    let call = past("Bash", &bash("git status"), false);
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
    let call = past("Bash", &bash("psql -f q.sql"), false);
    let text = "ERROR:  syntax error at or near \"FROM\"";
    assert_eq!(Shell::default().output(&ctx, &call, text, true), None);
}

#[test]
fn a_plain_failure_says_nothing() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let call = past("Bash", &bash("cargo test"), false);
    let text = "test result: FAILED. 1 passed; 1 failed";
    assert_eq!(Shell::default().output(&ctx, &call, text, true), None);
}

use super::Scratch;
use crate::hooks::guardrails::testing::attempt;

#[test]
fn nothing_outside_the_workspace_is_reached_not_even_a_folder_that_was_added() {
    let allowed = |path: &str| {
        let attempt = attempt("Read", "{}", &[path]);
        Scratch.check(&attempt.get(), &[]).is_ok()
    };
    assert!(allowed("src/main.rs"));
    for path in [
        "/tmp/other-session.txt",
        "/private/tmp/x",
        "../../tmp/x",
        "/srv/added/a",
    ] {
        assert!(!allowed(path), "{path}");
    }
}

#[test]
fn the_agent_cannot_ask_for_a_command_that_changes_the_computer() {
    let allowed = |command: &str| {
        let attempt = attempt(
            "RunSlashCommand",
            &format!(r#"{{"command":"{command}"}}"#),
            &[],
        );
        Scratch.check(&attempt.get(), &[]).is_ok()
    };
    assert!(allowed("/compact") && allowed("rename the login work"));
    for command in [
        "/add-dir /",
        "/plugins install a/b",
        "/config",
        "/provider",
        "/",
    ] {
        assert!(!allowed(command), "{command}");
    }
}

fn told(tool: &str, paths: &[&str]) -> Result<(), String> {
    Scratch.check(&attempt(tool, "{}", paths).get(), &[])
}

#[test]
fn a_command_reads_and_writes_the_sandbox_s_own_tmp_beside_the_workspace() {
    for tool in ["Bash", "Monitor"] {
        for paths in [
            &["/tmp/check.log"][..],
            &["/private/tmp/check.log"],
            &["/tmp"],
            &["/work/app", "/tmp/check.log", "src/main.rs"],
            &["/tmp/a/../check.log"],
        ] {
            assert_eq!(told(tool, paths), Ok(()), "{tool} {paths:?}");
        }
    }
}

#[test]
fn a_command_reaches_nothing_else_even_beside_a_path_that_is_free() {
    for tool in ["Bash", "Monitor"] {
        for paths in [
            &["/etc/passwd"][..],
            &["/work/app", "/tmp/check.log", "/etc/passwd"],
            &["/tmp/../etc/passwd"],
            &["/tmp-other/x"],
            &["/work/app-other/x"],
            &["../../var/tmp/x"],
            &["/var/tmp/x"],
        ] {
            let refused = told(tool, paths).unwrap_err();
            assert!(refused.contains("holds only the workspace /work/app"));
        }
    }
}

#[test]
fn a_file_tool_is_kept_from_the_computer_s_tmp_and_told_to_use_a_command() {
    for tool in ["Read", "Write", "Edit", "Grep", "Glob", "NotebookEdit"] {
        for path in ["/tmp/check.log", "/private/tmp/x", "../../tmp/x"] {
            let refused = told(tool, &["src/main.rs", path]).unwrap_err();
            assert!(refused.contains("there with Bash"), "{tool}: {refused}");
        }
        let refused = told(tool, &["/etc/passwd"]).unwrap_err();
        assert!(!refused.contains("with Bash"), "{tool}: {refused}");
    }
}

use super::Scratch;
use crate::hooks::guardrails::testing::attempt;

#[test]
fn nothing_outside_the_workspace_is_reached_not_even_a_folder_that_was_added() {
    let allowed = |path: &str| {
        let attempt = attempt("read", "{}", &[path]);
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

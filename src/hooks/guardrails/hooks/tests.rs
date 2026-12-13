use super::Hooks;
use crate::hooks::guardrails::testing::attempt;
use sdk::Guardrail;

fn checked(tool: &str, command: &str) -> Result<(), String> {
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    Hooks.check(&attempt(tool, &args.to_json(), &[]).get(), &[])
}

#[test]
fn a_git_command_that_skips_the_hooks_is_refused() {
    for skipping in [
        "git commit --no-verify -m 'ci: x'",
        "cd w && git add -A && git commit -qam \"ci: x\" --no-verify && git log -1",
        "git push --no-verify origin main",
        "git commit -n -m wip",
        "git commit -qnm wip",
        "git commit -m wip -n",
        "git -c core.hooksPath=/dev/null commit -m wip",
        "git -C repo merge --no-verify topic",
    ] {
        let refused = checked("Bash", skipping).unwrap_err();
        assert!(
            refused.contains("skips the repository's git hooks"),
            "{skipping}"
        );
    }
}

#[test]
fn git_commands_that_keep_the_hooks_and_other_tools_pass() {
    for keeping in [
        "git commit -m 'fix: handle -n in args'",
        "git commit -am wip",
        "git commit -mfix-n",
        "git commit -S -m signed",
        "git commit --author 'n <n@x>' -m x",
        "git log -n 5",
        "git grep -n --no-verify",
        "echo --no-verify",
        "head -n 3 file && git status",
        "git push origin main",
    ] {
        assert_eq!(checked("Bash", keeping), Ok(()), "{keeping}");
    }
    assert_eq!(checked("Read", "git commit --no-verify"), Ok(()));
}

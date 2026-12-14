use super::Hooks;
use crate::hooks::guardrails::testing::attempt;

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
        "git commit --no-verif -m x",
        "git commit --no-v -m x",
        "git --config-env=core.hooksPath=HOME commit -m x",
        "git --config-env core.hooksPath=HOME commit -m x",
        "/usr/bin/git commit -n -m x",
        "sh -c 'git commit -n'",
        "bash -lc \"git push --no-verify\"",
        "eval git commit -n -m x",
        "GIT_CONFIG_COUNT=0 git commit",
        "export GIT_CONFIG_COUNT=0; git commit -m x",
        "env -u GIT_CONFIG_COUNT git commit -m x",
        "GIT_DIR=/tmp/other/.git git commit -m x",
        "git commit $'--no-verify' -m x",
        "git commit {--no-verify,-m} x",
        "git -c include.path=/tmp/hooks.cfg commit -m x",
        "git pull --no-verify",
        "git am -n 0001.patch",
        "git commit -m x > out.log --no-verify",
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
        "git commit --no-verbose -m x",
        "git commit --no-edit --amend",
        "GIT_EDITOR=true git rebase --continue",
        "git log HEAD@{1} --no-verify",
        "sh -c 'git commit -m wip'",
    ] {
        assert_eq!(checked("Bash", keeping), Ok(()), "{keeping}");
    }
    assert_eq!(checked("Read", "git commit --no-verify"), Ok(()));
}

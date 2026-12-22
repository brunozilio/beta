use super::{Quiet, quiet};

const MERGE: &str = "git merge --no-commit origin/main 2>&1 | tail -15; echo ---; git diff --cached origin/main --stat; echo ===; grep -rnE 'back(ground)?|a;b' cli/src | head -2; grep -rnE 'none' cli";

fn wrong(line: &str) -> bool {
    line.contains("error:") || line.contains("FAIL")
}

fn read(command: &str, printed: &str) -> Option<Quiet> {
    quiet(command, printed, wrong)
}

#[test]
fn a_last_command_that_only_looked_says_what_its_status_one_means() {
    for command in [
        MERGE,
        "cat a | grep b",
        "cd /w && rg none src",
        "FOO=1 git -C /w grep none",
        "which nothere",
        "command -v nothere",
        "pgrep -f x > /dev/null 2>&1",
        "for f in a b; do grep x \"$f\"; done",
        "cargo test; grep -c none out.log",
        "make || grep none log",
    ] {
        assert_eq!(
            read(command, "Already up to date.\n"),
            Some(Quiet::Nothing),
            "{command}"
        );
    }
    for command in [
        "diff a b",
        "git diff --exit-code",
        "git diff --quiet HEAD",
        "cmp a b",
    ] {
        assert_eq!(read(command, "< a\n> b"), Some(Quiet::Differs), "{command}");
    }
    for command in ["test -f a", "[ -d b ]", "true; [[ $x == y ]]"] {
        assert_eq!(read(command, ""), Some(Quiet::Untrue), "{command}");
    }
}

#[test]
fn anything_else_keeps_its_failure() {
    for command in [
        "cargo test",
        "grep x a; cargo build",
        "grep x a | xargs rm",
        "echo 'a; grep b'",
        "npm test $(grep -l x src)",
        "npm test \"$(grep -l x src)\"",
        "! grep x a",
        "if grep x a; then exit 1; fi",
        "git merge origin/main",
        "",
    ] {
        assert_eq!(read(command, ""), None, "{command}");
    }
}

#[test]
fn a_search_that_may_not_have_run_is_believed_only_with_no_sign_of_trouble() {
    let failed = "FAIL src/a.test.ts";
    assert_eq!(read("npm test && grep none log", failed), None);
    assert_eq!(
        read("npm test && grep none log", "ok"),
        Some(Quiet::Nothing)
    );
    assert_eq!(
        read(
            "cd /nowhere && grep a b",
            "sh: cd: /nowhere: No such file or directory"
        ),
        None
    );
    assert_eq!(read("set -eo pipefail; npm test | grep none", failed), None);
    assert_eq!(
        read("npm test; grep none log", failed),
        Some(Quiet::Nothing)
    );
    assert_eq!(
        read("find /nowhere", "find: /nowhere: No such file or directory"),
        None
    );
}

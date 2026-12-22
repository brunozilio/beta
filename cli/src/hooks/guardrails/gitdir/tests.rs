use super::GitFolders;
use crate::hooks::guardrails::testing::{attempt, edit, read};
use sdk::ports::Files;

fn rail() -> GitFolders {
    GitFolders::new("/home/ana")
}

fn ran(command: &str, folder: &str) -> Option<String> {
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    rail().confirm(&attempt("Bash", &args.to_json(), &[folder]).get())
}

#[test]
fn a_file_tool_that_writes_inside_a_git_folder_asks_the_person() {
    for path in [
        "/work/app/.git/config",
        "/work/app/.git/hooks/pre-commit",
        "/work/app/.git/info/attributes",
        "/work/app/vendor/lib/.git/config",
        "/work/app/.git",
        "/work/app/sub/.GIT/config",
        "/repo/.git/worktrees/app/config.worktree",
    ] {
        let asked = rail().confirm(&edit(&[path]).get());
        assert!(
            asked.is_some_and(|reason| reason.contains("inside a git folder")),
            "{path}"
        );
    }
}

#[test]
fn a_bare_repository_or_a_separate_git_folder_is_known_by_what_it_holds() {
    let held = edit(&["/srv/mirror/hooks/post-checkout"]);
    held.files()
        .write("/srv/mirror/HEAD", "ref: refs/heads/main")
        .unwrap();
    held.files()
        .write("/srv/mirror/objects/info/x", "")
        .unwrap();
    assert!(rail().confirm(&held.get()).is_some());
    let worktree = edit(&["/srv/admin/config.worktree"]);
    worktree.files().write("/srv/admin/HEAD", "abc").unwrap();
    worktree
        .files()
        .write("/srv/admin/commondir", "..")
        .unwrap();
    assert!(rail().confirm(&worktree.get()).is_some());
}

#[test]
fn ordinary_files_and_names_that_only_start_like_git_are_written_without_asking() {
    for path in [
        "/work/app/src/main.rs",
        "/work/app/.gitignore",
        "/work/app/.github/workflows/check.yml",
        "/work/app/.gitattributes",
        "/work/app/HEAD",
    ] {
        assert_eq!(rail().confirm(&edit(&[path]).get()), None, "{path}");
    }
}

#[test]
fn a_command_that_names_a_git_folder_or_runs_inside_one_asks() {
    for (command, folder) in [
        ("echo '[core] pager = x' >> .git/config", "/work/app"),
        ("cp hook.sh .git/hooks/post-checkout", "/work/app"),
        ("sh -c 'printf x > .git/info/attributes'", "/work/app"),
        ("mv evil .git", "/work/app"),
        ("echo x > config", "/work/app/.git"),
        ("echo x > .gi?/config", "/work/app"),
        ("printf 'gitdir: x' > sub/.git", "/work/app"),
    ] {
        assert!(ran(command, folder).is_some(), "{command}");
    }
}

#[test]
fn git_commands_that_write_the_git_folder_themselves_keep_running_without_asking() {
    for command in [
        "git commit -m 'fix: the parser'",
        "git add src/main.rs .gitignore",
        "git worktree add .agents/worktrees/T-1 -b T-1",
        "git config user.name Ana",
        "cargo build --target-dir $TMPDIR/x",
        "make check",
    ] {
        assert_eq!(ran(command, "/work/app"), None, "{command}");
    }
}

#[test]
fn a_read_never_asks() {
    let held = read(&["/work/app/.git/config"]);
    assert_eq!(rail().confirm(&held.get()), None);
    let listed = read(&["/work/app/.git"])
        .named("Bash")
        .with_args(r#"{"command":"cat .git/config"}"#);
    assert_eq!(rail().confirm(&listed.get()), None);
}

#[test]
fn setting_a_git_key_that_names_a_program_asks_wherever_it_runs() {
    for command in [
        "git config core.hooksPath /tmp/h",
        "git config --global core.fsmonitor ./x",
        "git -c core.pager='sh -c x' log",
    ] {
        let asked = ran(command, "/work/app");
        assert!(
            asked.is_some_and(|reason| reason.contains("run a program")),
            "{command}"
        );
    }
    assert_eq!(ran("git config --get core.pager", "/work/app"), None);
}

#[test]
fn a_folder_only_the_shell_knows_is_shown_as_the_command_wrote_it() {
    let asked = ran("rm -rf $d/.git \"${other}/.git\" $d/.git", "/work/app").unwrap();
    assert!(
        asked.starts_with("this writes in $d/.git, ${other}/.git, inside"),
        "{asked}"
    );
    let both = ran("rm -rf $a/.git $b/.git", "/work/app").unwrap();
    assert!(
        both.starts_with("this writes in $a/.git, $b/.git, inside"),
        "{both}"
    );
}

#[test]
fn a_repository_made_in_a_fresh_temporary_folder_is_no_one_s_but_the_task_s_own_still_asks() {
    let probe = "d=$(mktemp -d /tmp/probe-XXXX); cd $d; git init -q; ls $d/.git; echo x > $d/.git/hooks/a; rm -rf $d";
    assert_eq!(ran(probe, "/work/app"), None);
    for real in [
        "echo x > api/.git/hooks/a",
        "cd $d; echo x > .git/hooks/a",
        "echo x > $other/.git/hooks/a",
        "cp a /work/app/api/.git/config",
    ] {
        let command = format!("d=$(mktemp -d); touch $d/.git/x; {real}");
        assert!(ran(&command, "/work/app").is_some(), "{command}");
    }
}

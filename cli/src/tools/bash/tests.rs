use super::*;
use sdk::ports::Output as Ran;
use testkit::{Rig, args};

fn says(status: i32, text: &str) -> Result<Ran, String> {
    Ok(Ran {
        status,
        text: text.into(),
    })
}

fn ended(text: &str, folder: &str) -> Result<Ran, String> {
    says(0, &format!("{text}\n\u{1e}cwd={folder}\n"))
}

#[test]
fn the_description_points_file_changes_to_the_file_tools() {
    let text = Bash::default().description();
    assert!(text.contains("is never created or changed with it"));
    assert!(text.contains("a command's own output to a log"));
    assert!(text.contains("Write") && text.contains("Edit"));
    assert!(text.contains("run_in_background"));
}

#[test]
fn a_script_gets_the_whole_output_the_model_gets_cut() {
    let long = "line\n".repeat(5_000);
    let rig = Rig::new()
        .shell_says(says(0, &long))
        .shell_says(says(0, &long))
        .shell_says(says(2, "no"));
    let input = args(r#"{"command":"cat big"}"#);
    let bash = Bash::default();
    let whole = bash.run_whole(&rig.ctx(), &input).unwrap().text;
    assert_eq!(whole, long);
    assert!(bash.run(&rig.ctx(), &input).unwrap().len() < long.len());
    let failed = bash.run_whole(&rig.ctx(), &input).unwrap_err();
    assert_eq!(failed, "exit status 2:\nno");
}

#[test]
fn runs_in_the_root_with_the_default_timeout_and_the_co_author_mark() {
    let rig = Rig::new().shell_says(says(0, "hi\n"));
    let out = Bash::default()
        .run(
            &rig.ctx(),
            &args(r#"{"command":"echo hi","description":"Say hi"}"#),
        )
        .unwrap();
    assert_eq!(out, "hi\n");
    let calls = rig.shell.calls.lock().unwrap();
    assert!(calls[0].0.starts_with("echo hi\n__status=$?"));
    assert_eq!((calls[0].1.as_str(), calls[0].2), ("/work", 120_000));
    let marked = rig.shell.marked.lock().unwrap();
    assert_eq!(
        marked[0][0],
        format!("{}=1", super::super::coauthor::mark())
    );
}

#[test]
fn a_read_only_command_runs_with_git_kept_from_bare_folders_monitors_pagers_and_signers() {
    let rig = Rig::new()
        .shell_says(says(0, "clean\n"))
        .shell_says(says(0, "built\n"));
    let bash = Bash::default();
    bash.run(&rig.ctx(), &args(r#"{"command":"cd sub && git status"}"#))
        .unwrap();
    bash.run(&rig.ctx(), &args(r#"{"command":"make"}"#))
        .unwrap();
    let marked = rig.shell.marked.lock().unwrap();
    let neutral = marked[0][1].as_str();
    for setting in [
        "GIT_CONFIG_PARAMETERS=",
        "'safe.bareRepository=explicit'",
        "'core.fsmonitor=false'",
        "'core.pager=cat'",
        "'log.showSignature=false'",
        "'gpg.program=gpg'",
        "'gpg.ssh.program=ssh-keygen'",
        "'gpg.x509.program=gpgsm'",
    ] {
        assert!(neutral.contains(setting), "{setting}");
    }
    assert_eq!(marked[0][2], "GIT_OPTIONAL_LOCKS=0");
    assert_eq!(marked[1].len(), 1);
}

#[test]
fn the_folder_a_command_moves_to_is_where_the_next_one_runs() {
    let worktree = toolbox::brand::fill("/work/{folder}/worktrees/ABC-1");
    let rig = Rig::new()
        .with_file(&format!("{worktree}/README.md"), "x")
        .shell_says(ended("", &worktree))
        .shell_says(ended("built", &worktree));
    let bash = Bash::default();
    let into = args(&toolbox::brand::fill(
        r#"{"command":"cd {folder}/worktrees/ABC-1"}"#,
    ));
    assert_eq!(
        bash.paths_in(&rig.ctx(), &into),
        vec![toolbox::brand::fill("{folder}/worktrees/ABC-1")]
    );
    bash.run(&rig.ctx(), &into).unwrap();
    let make = args(r#"{"command":"make","timeout":300000}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &make), vec![worktree.clone()]);
    let mut other = rig.ctx();
    other.agent = "explore-1";
    assert!(bash.paths_in(&other, &make).is_empty());
    assert_eq!(bash.run(&rig.ctx(), &make).unwrap(), "built");
    let calls = rig.shell.calls.lock().unwrap();
    assert_eq!(
        (calls[1].1.as_str(), calls[1].2),
        (worktree.as_str(), 300_000)
    );
    assert!(
        Bash::default()
            .paths_in(&rig.ctx(), &args(r#"{"command":"ls"}"#))
            .is_empty()
    );
    assert!(!Bash::default().edits());
}

#[test]
fn a_background_command_returns_its_task_id_at_once() {
    let rig = Rig::new();
    let input = args(r#"{"command":"npm start","run_in_background":true}"#);
    let bash = Bash::default();
    let out = bash.run(&rig.ctx(), &input).unwrap();
    assert!(out.starts_with("Started bg_1 in the background."));
    let started = rig.shell.started.lock().unwrap();
    assert_eq!(started[0], ("npm start".into(), "/work".into()));
    assert!(!bash.read_only_for(&input));
    assert!(bash.read_only_for(&args(r#"{"command":"git status"}"#)));
}

#[test]
fn the_command_is_watched_for_the_person_pressing_escape() {
    let rig = Rig::new().shell_says(says(0, "hi\n"));
    Bash::default()
        .run(&rig.ctx(), &args(r#"{"command":"echo hi"}"#))
        .unwrap();
    assert_eq!(*rig.shell.stopped.lock().unwrap(), vec![false]);
}

#[test]
fn an_interrupted_command_says_so_and_keeps_what_it_printed() {
    let rig = Rig::new().cancelled().shell_says(says(130, "started\n"));
    let failed = Bash::default()
        .run(&rig.ctx(), &args(r#"{"command":"sleep 30"}"#))
        .unwrap_err();
    assert_eq!(*rig.shell.stopped.lock().unwrap(), vec![true]);
    assert_eq!(
        failed,
        "the person interrupted the command and it was stopped; it printed this before:\nstarted\n"
    );
}

#[test]
fn an_interrupted_command_that_printed_nothing_says_only_that() {
    let rig = Rig::new().cancelled().shell_says(says(130, ""));
    let failed = Bash::default()
        .run(&rig.ctx(), &args(r#"{"command":"sleep 30"}"#))
        .unwrap_err();
    assert_eq!(
        failed,
        "the person interrupted the command and it was stopped"
    );
}

#[test]
fn the_main_agent_s_command_shows_its_output_while_it_runs() {
    let rig = Rig::new().shell_says(ended("compiling", "/work"));
    Bash::default()
        .run(&rig.ctx(), &args(r#"{"command":"make"}"#))
        .unwrap();
    assert_eq!(*rig.front.running.lock().unwrap(), vec!["compiling"]);
    let quiet = Rig::new().shell_says(ended("compiling", "/work"));
    let mut helper = quiet.ctx();
    helper.agent = "explore-1";
    Bash::default()
        .run(&helper, &args(r#"{"command":"make"}"#))
        .unwrap();
    assert!(quiet.front.running.lock().unwrap().is_empty());
}

#[test]
fn a_given_folder_is_where_one_command_starts_and_is_not_kept() {
    let rig = Rig::new()
        .with_file("/work/app/x", "x")
        .shell_says(ended("", "/work/app/sub"))
        .shell_says(ended("", "/work"));
    let bash = Bash::default();
    let given = args(r#"{"command":"cd sub && make","folder":"app"}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &given), vec!["/work/app/sub"]);
    bash.run(&rig.ctx(), &given).unwrap();
    bash.run(&rig.ctx(), &args(r#"{"command":"ls"}"#)).unwrap();
    let calls = rig.shell.calls.lock().unwrap();
    assert_eq!(calls[0].1, "/work/app");
    assert_eq!(calls[1].1, "/work");
}

#[test]
fn a_kept_folder_that_was_removed_is_judged_as_the_root_the_command_will_run_in() {
    let worktree = toolbox::brand::fill("/work/{folder}/worktrees/ABC-1");
    let rig = Rig::new()
        .shell_says(ended("", &worktree))
        .shell_says(ended("", "/work"));
    let bash = Bash::default();
    let remove = args(r#"{"command":"git worktree remove --force \"$(pwd)\""}"#);
    bash.run(&rig.ctx(), &remove).unwrap();
    let reset = args(r#"{"command":"git reset --hard"}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &reset), vec!["/work"]);
    let moved = args(r#"{"command":"cd src && make"}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &moved), vec!["/work/src"]);
    bash.run(&rig.ctx(), &reset).unwrap();
    assert_eq!(rig.shell.calls.lock().unwrap()[1].1, "/work");
}

#[test]
fn a_read_declares_every_file_it_names_so_the_workspace_holds_it_like_the_read_tool() {
    let rig = Rig::new();
    let bash = Bash::default();
    let outside = args(r#"{"command":"cat /etc/passwd && head -c 200 < /proc/1/environ"}"#);
    assert_eq!(
        bash.paths_in(&rig.ctx(), &outside),
        vec!["/work", "/etc/passwd", "/work/200", "/proc/1/environ"]
    );
    let moved = args(r#"{"command":"cd src && grep -rn '/api/v1' ../docs"}"#);
    assert_eq!(bash.paths_in(&rig.ctx(), &moved), vec!["src", "/work/docs"]);
    let written = args(r#"{"command":"cat /etc/passwd > out.txt"}"#);
    assert!(bash.paths_in(&rig.ctx(), &written).is_empty());
    let later = args(r#"{"command":"cat /etc/passwd","run_in_background":true}"#);
    assert!(bash.paths_in(&rig.ctx(), &later).is_empty());
}

#[test]
fn a_folder_only_the_sandbox_s_tmp_holds_is_kept_until_a_command_cannot_enter_it() {
    let rig = Rig::new()
        .shell_says(ended("", "/tmp/only-inside"))
        .shell_says(ended("built", "/tmp/only-inside"))
        .shell_says(Err("/tmp/only-inside is not a folder".to_string()))
        .shell_says(ended("", "/work"));
    let bash = Bash::default();
    let make = args(r#"{"command":"make"}"#);
    bash.run(&rig.ctx(), &args(r#"{"command":"cd /tmp/only-inside"}"#))
        .unwrap();
    assert_eq!(bash.paths_in(&rig.ctx(), &make), ["/tmp/only-inside"]);
    bash.run(&rig.ctx(), &make).unwrap();
    let refused = bash.run(&rig.ctx(), &make).unwrap_err();
    assert!(
        refused.ends_with("the next command starts in /work"),
        "{refused}"
    );
    bash.run(&rig.ctx(), &make).unwrap();
    let calls = rig.shell.calls.lock().unwrap();
    let folders: Vec<&str> = calls.iter().map(|call| call.1.as_str()).collect();
    let inside = "/tmp/only-inside";
    assert_eq!(folders, ["/work", inside, inside, "/work"]);
}

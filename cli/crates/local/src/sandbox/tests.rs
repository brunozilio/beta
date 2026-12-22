use super::linked::linked;
use super::places::{cause, under};
use super::{Sandbox, Settings};
use crate::shell::Shell;
use sdk::ports::Shell as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const IMAGE: &str = "alpine:3";

fn settings() -> Settings {
    Settings {
        runtime: "docker".to_string(),
        image: IMAGE.to_string(),
        network: false,
        memory: "256m".to_string(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: vec![("GIVEN".to_string(), "yes".to_string())],
    }
}

fn root(name: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let folder = format!("{home}/.cache/sandbox-tests/{name}-{}", std::process::id());
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let real = fs::canonicalize(&folder).unwrap();
    real.to_string_lossy().into_owned()
}

fn ready() -> bool {
    Command::new("docker")
        .args(["image", "inspect", IMAGE])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn a_folder_is_held_by_its_whole_name() {
    assert!(under("/work", "/work") && under("/work/", "/work/a"));
    assert!(!under("/work", "/workshop") && !under("/work", "/"));
}

#[test]
fn the_container_gets_no_privilege_and_no_value_on_its_command_line() {
    let root = root("arguments");
    let sandbox = Sandbox::new(settings(), &root);
    let line = sandbox.confined().unwrap().join(" ");
    for wanted in [
        "--cap-drop ALL",
        "no-new-privileges",
        "--network none",
        "--memory 256m",
        "-e GIVEN ",
    ] {
        assert!(line.contains(wanted), "{wanted}: {line}");
    }
    assert!(!line.contains("GIVEN=yes") && !line.contains("docker.sock"));
    let refused = sandbox.command(("eval \"$1\"", "ls"), "/", &[]);
    assert!(refused.err().unwrap().contains("outside the sandbox"));
    let odd = Settings {
        mounts: vec!["/a,target=/etc".to_string()],
        ..settings()
    };
    assert!(Sandbox::new(odd, &root).confined().is_err());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn commands_run_inside_see_only_the_folder_and_leave_nothing_behind() {
    if !ready() {
        return;
    }
    let root = root("inside");
    let outside = format!("{root}-outside");
    fs::write(&outside, "secret").unwrap();
    let sandbox = Sandbox::new(settings(), &root);
    let shell = Shell::new(vec![("HOST_ONLY".to_string(), "x".to_string())]).confined(sandbox);
    let ran = |command: &str| shell.run(command, &root, 20_000).unwrap();
    assert!(ran("cat /etc/os-release").text.contains("Alpine"));
    assert_eq!(ran("echo \"$GIVEN-$HOST_ONLY\"").text, "yes-\n");
    assert_ne!(ran(&format!("cat '{outside}'")).status, 0);
    ran("echo made > kept.txt; touch /tmp/stays");
    assert_eq!(
        fs::read_to_string(format!("{root}/kept.txt")).unwrap(),
        "made\n"
    );
    assert_eq!(ran("ls /tmp/stays").status, 0);
    assert_eq!(ran("exit 7").status, 7);
    let mine = shell.run_with("echo $K", &root, 20_000, &[("K", "v")]);
    assert_eq!(mine.unwrap().text, "v\n");
    let start = Instant::now();
    assert!(shell.run("sleep 98765", &root, 1_000).is_err());
    assert!(start.elapsed() < Duration::from_secs(15));
    let job = shell.start("sleep 87654", &root).unwrap();
    shell.stop(&job).unwrap();
    let left = ran("ps").text;
    assert!(!left.contains("98765") && !left.contains("87654"), "{left}");
    let name = {
        let hostname = ran("hostname").text;
        hostname.trim().to_string()
    };
    drop(shell);
    let listed = Command::new("docker").args(["ps", "-aq"]).output().unwrap();
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(!listed.contains(&name[..12]), "{listed}");
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_file(&outside);
}

#[test]
fn only_a_command_the_program_granted_runs_outside_and_once() {
    let root = root("granted");
    let missing = Settings {
        runtime: "no-such-runtime".to_string(),
        ..settings()
    };
    let shell = Shell::new(Vec::new()).confined(Sandbox::new(missing, &root));
    let grant = shell.grant();
    grant.allow("echo ours");
    assert_eq!(shell.run("echo ours", &root, 5_000).unwrap().text, "ours\n");
    let refused = shell.run("echo ours", &root, 5_000).unwrap_err();
    assert!(
        refused.contains("the sandbox needs no-such-runtime"),
        "{refused}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_worktree_brings_the_repository_it_belongs_to_and_a_forged_one_brings_nothing() {
    let root = root("linked");
    let main = format!("{root}/main");
    let tree = format!("{root}/tree");
    let secret = format!("{root}/other/.git");
    fs::create_dir_all(format!("{main}/.git/worktrees/tree")).unwrap();
    fs::create_dir_all(&tree).unwrap();
    fs::create_dir_all(&secret).unwrap();
    fs::write(format!("{main}/.git/HEAD"), "ref: x").unwrap();
    fs::write(format!("{secret}/HEAD"), "ref: x").unwrap();
    fs::write(
        format!("{main}/.git/worktrees/tree/gitdir"),
        format!("{tree}/.git"),
    )
    .unwrap();
    fs::write(
        format!("{tree}/.git"),
        format!("gitdir: {main}/.git/worktrees/tree\n"),
    )
    .unwrap();
    let common = |root: &str| linked(Path::new(root)).map(|found| found.common);
    assert_eq!(common(&tree), Some(PathBuf::from(format!("{main}/.git"))));
    assert_eq!(common(&main), None);
    fs::write(
        format!("{tree}/.git"),
        format!("gitdir: {secret}/worktrees/tree\n"),
    )
    .unwrap();
    assert_eq!(common(&tree), None);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_cause_is_told_and_not_the_runtime_s_advice() {
    let said = "Unable to find image\ndocker: Error response from daemon: no space left\n\nRun 'docker run --help' for more information\n";
    assert!(cause(said).contains("no space left"));
    assert_eq!(cause("one\ntwo\n"), "two");
    assert_eq!(cause(" \n"), "it said nothing");
}

#[test]
fn the_program_s_own_folder_inside_the_workspace_is_hidden_under_an_empty_one() {
    let root = root("hidden");
    let home = format!("{root}/.kept");
    fs::create_dir_all(&home).unwrap();
    let sandbox = Sandbox::new(settings(), &root).hiding(&home);
    let line = sandbox.confined().unwrap().join(" ");
    assert!(
        line.contains(&format!("--mount type=bind,source={root},target={root} ")),
        "{line}"
    );
    assert!(
        line.contains(&format!("--mount type=tmpfs,target={home} ")),
        "{line}"
    );
    let elsewhere = Sandbox::new(settings(), &root).hiding("/nowhere/.kept");
    let line = elsewhere.confined().unwrap().join(" ");
    assert!(!line.contains("tmpfs"), "{line}");
}

#[test]
fn a_workspace_that_is_the_program_s_own_folder_or_inside_it_is_refused() {
    let root = root("inside");
    let inner = format!("{root}/work");
    fs::create_dir_all(&inner).unwrap();
    for given in [&root, &inner] {
        let refused = Sandbox::new(settings(), given).hiding(&root).confined();
        assert!(
            refused.is_err_and(|reason| reason.contains("project folder")),
            "{given}"
        );
    }
}

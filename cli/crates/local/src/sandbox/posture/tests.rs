use super::super::network::Network;
use super::super::{Posture, Sandbox, Settings};
use crate::shell::Shell;
use crate::testing::program;
use sdk::ports::Shell as _;
use std::fs;

fn folder(name: &str) -> String {
    let folder = std::env::temp_dir().join(format!("frozen-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("work")).unwrap();
    let real = fs::canonicalize(&folder).unwrap();
    real.to_string_lossy().into_owned()
}

fn settings(runtime: &str) -> Settings {
    Settings {
        runtime: runtime.to_string(),
        image: "x".to_string(),
        network: Network::Shared,
        memory: String::new(),
        cpus: String::new(),
        mounts: Vec::new(),
        variables: Vec::new(),
    }
}

#[test]
fn everything_is_mounted_read_only_and_nothing_leaves() {
    let base = folder("mounts");
    let root = format!("{base}/work");
    let sandbox = Sandbox::new(settings("docker"), &root).hiding(&base);
    assert!(sandbox.confined().is_err());
    let sandbox = Sandbox::new(settings("docker"), &root);
    let open = sandbox.confined().unwrap();
    assert!(open.contains(&format!("type=bind,source={root},target={root}")));
    let shut = sandbox.held(Posture::Frozen).confined().unwrap();
    let mut bound = shut.iter().filter(|each| each.starts_with("type=bind"));
    assert!(bound.all(|each| each.ends_with(",readonly")), "{shut:?}");
    assert!(shut.join(" ").contains("--network none"));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_command_marked_so_runs_in_a_container_of_its_own_and_never_outside() {
    let base = folder("apart");
    let (root, runtime, log) = (
        format!("{base}/work"),
        format!("{base}/runtime"),
        format!("{base}/log"),
    );
    let script =
        format!("#!/bin/sh\necho \"$*\" >> '{log}'\n[ \"$1\" = run ] && exec cat\nexit 0\n");
    program(&runtime, &script);
    let shell = Shell::new(Vec::new()).confined(Sandbox::new(settings(&runtime), &root));
    let name = toolbox::tasks::frozen();
    let mark = [(name.as_str(), "1")];
    shell.run("ls", &root, 20_000).unwrap();
    shell.run_with("touch a", &root, 20_000, &mark).unwrap();
    shell.run_with("touch b", &root, 20_000, &mark).unwrap();
    let said = fs::read_to_string(&log).unwrap();
    let runs: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("run "))
        .collect();
    assert_eq!(runs.len(), 2, "{said}");
    assert!(!runs[0].contains("readonly") && runs[1].contains("readonly"));
    let alone = Shell::new(Vec::new()).run_with("touch a", &root, 20_000, &mark);
    assert!(alone.is_err() && !fs::exists(format!("{root}/a")).unwrap());
    drop(shell);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_draft_writes_only_the_prototype_and_brings_nothing_of_the_settings() {
    let base = folder("draft");
    let root = format!("{base}/work");
    let own = Settings {
        mounts: vec![base.clone()],
        variables: vec![("TOKEN".to_string(), "secret".to_string())],
        ..settings("docker")
    };
    let draft = Sandbox::new(own, &root).held(Posture::Draft);
    let line = draft.confined().unwrap();
    let bound = line.iter().filter(|each| each.starts_with("type=bind"));
    let open: Vec<&String> = bound.filter(|each| !each.ends_with(",readonly")).collect();
    let prototype = format!("{root}/.agents/prototype");
    assert_eq!(
        open,
        [&format!("type=bind,source={prototype},target={prototype}")]
    );
    let line = line.join(" ");
    assert!(!line.contains("TOKEN") && !line.contains("--network none"));
    assert!(!line.contains(&format!("source={base},")));
    assert!(draft.holds(&base).is_err() && draft.holds(&prototype).is_ok());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn a_prototype_folder_that_is_a_link_is_refused() {
    for (name, link) in [("holder", ".agents"), ("itself", ".agents/prototype")] {
        let base = folder(name);
        let (root, outside) = (format!("{base}/work"), format!("{base}/outside"));
        fs::create_dir_all(&outside).unwrap();
        if link != ".agents" {
            fs::create_dir(format!("{root}/.agents")).unwrap();
        }
        std::os::unix::fs::symlink(&outside, format!("{root}/{link}")).unwrap();
        let draft = Sandbox::new(settings("docker"), &root).held(Posture::Draft);
        assert!(draft.confined().unwrap_err().contains("plain folder"));
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&base);
    }
}

#[test]
fn a_command_marked_draft_runs_in_a_third_container_and_frozen_wins() {
    let base = folder("third");
    let (root, runtime, log) = (
        format!("{base}/work"),
        format!("{base}/runtime"),
        format!("{base}/log"),
    );
    let script =
        format!("#!/bin/sh\necho \"$*\" >> '{log}'\n[ \"$1\" = run ] && exec cat\nexit 0\n");
    program(&runtime, &script);
    let shell = Shell::new(Vec::new()).confined(Sandbox::new(settings(&runtime), &root));
    let (draft, frozen) = (toolbox::tasks::draft(), toolbox::tasks::frozen());
    let marks = [(draft.as_str(), "1"), (frozen.as_str(), "1")];
    shell.run("ls", &root, 20_000).unwrap();
    shell.run_with("a", &root, 20_000, &marks[..1]).unwrap();
    shell.run_with("b", &root, 20_000, &marks).unwrap();
    let kept = shell.draft().unwrap().housed().unwrap().container;
    let said = fs::read_to_string(&log).unwrap();
    let mut runs = said.lines().filter(|line| line.starts_with("run "));
    let (open, second, third) = (runs.next(), runs.next().unwrap(), runs.next().unwrap());
    assert!(open.is_some() && runs.next().is_none(), "{said}");
    assert!(second.contains(&kept) && !second.contains("--network none"));
    assert!(third.contains("--network none"));
    assert!(Shell::new(Vec::new()).draft().is_none());
    drop(shell);
    let _ = fs::remove_dir_all(&base);
}

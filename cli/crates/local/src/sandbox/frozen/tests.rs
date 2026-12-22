use super::super::network::Network;
use super::super::{Sandbox, Settings};
use crate::shell::Shell;
use sdk::ports::Shell as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;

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
    let shut = sandbox.frozen().confined().unwrap();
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
    fs::write(&runtime, script).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o755)).unwrap();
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

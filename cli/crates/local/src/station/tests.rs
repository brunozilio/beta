use super::{NEEDED, arguments, image, roomy, waited};
use crate::sandbox::Housed;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_cancel_ends_the_build_and_a_failure_keeps_what_it_said() {
    let shell = |line: &str| {
        let mut command = Command::new("sh");
        command.args(["-c", line]).stderr(Stdio::piped());
        command.spawn().unwrap()
    };
    let started = Instant::now();
    let cancelled = waited(shell("exec sleep 30"), &|| true);
    assert_eq!(cancelled, Err("cancelled".to_string()));
    assert!(started.elapsed() < Duration::from_secs(10));
    let failed = waited(shell("echo no >&2; exit 1"), &|| false);
    assert_eq!(failed, Ok((false, "no\n".to_string())));
}

#[test]
fn an_image_a_week_old_or_of_unknown_age_is_built_again() {
    let week = 7 * 24 * 60 * 60;
    assert!(!super::stale("100\n", 100 + week - 1));
    assert!(super::stale("100", 100 + week));
    assert!(super::stale("<no value>", 100));
}

#[test]
fn the_image_a_rebuild_replaced_is_removed_without_force() {
    let folder = std::env::temp_dir().join(format!("runtime-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (runtime, log) = (folder.join("runtime"), folder.join("log"));
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{}'\n[ \"$2\" = inspect ] && echo 'old 1'\ncat > /dev/null\n",
        log.display()
    );
    let written = Command::new("sh")
        .args(["-c", "printf %s \"$1\" > \"$2\" && chmod +x \"$2\"", "sh"])
        .args([script.as_str(), runtime.to_str().unwrap()])
        .status();
    assert!(written.unwrap().success());
    super::built(runtime.to_str().unwrap(), &|| false).unwrap();
    let ran = std::fs::read_to_string(&log).unwrap();
    assert_eq!(ran.lines().last(), Some("image rm old"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_station_that_dies_leaves_its_last_words() {
    let said = b"one\ntwo\n\nthree\nthe station's browser did not come up\n";
    assert_eq!(
        super::last_lines(&said[..]),
        "two; three; the station's browser did not come up"
    );
}

#[test]
fn the_station_shares_the_sandbox_network_and_holds_no_project_file() {
    let housed = Housed {
        runtime: "docker".to_string(),
        container: "box".to_string(),
        user: (7, 8),
    };
    let line = arguments(&housed, "box-station", "/opt/program", "t1");
    let has = |wanted: &str| line.iter().any(|each| each == wanted);
    assert!(has("container:box") && has("7:8") && has("--rm") && has("no-new-privileges"));
    assert!(line.iter().any(|each| each.ends_with(".task=t1")));
    let mounts = line.iter().filter(|each| each.starts_with("type="));
    let mounts: Vec<&String> = mounts.collect();
    assert_eq!(mounts.len(), 1);
    assert!(mounts[0].contains("source=/opt/program,") && mounts[0].ends_with("readonly"));
    assert_eq!(line.last().map(String::as_str), Some("station"));
    assert!(has(&image()));
}

#[test]
fn a_server_short_of_memory_opens_no_screen() {
    assert!(roomy(Some(NEEDED - 1)).unwrap_err().contains("memory"));
    assert!(roomy(Some(NEEDED)).is_ok() && roomy(None).is_ok());
}

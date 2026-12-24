use super::{arguments, image, waited};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn an_image_a_week_old_is_built_again_under_a_name_that_follows_its_recipe() {
    let week = 7 * 24 * 60 * 60;
    assert!(!super::stale("100\n", 100 + week - 1));
    assert!(super::stale("100", 100 + week));
    assert!(super::stale("<no value>", 100));
    let (name, tag) = image()
        .split_once(':')
        .map(|(a, b)| (a.to_string(), b.len()))
        .unwrap();
    assert!(name.ends_with("-station") && tag == 16);
}

#[test]
fn a_replaced_program_is_found_where_it_was_installed() {
    let here = std::env::current_exe().unwrap();
    let replaced = format!("{} (deleted)", here.display());
    assert_eq!(super::installed(replaced.as_ref()).unwrap(), here);
    let gone = super::installed("/nonexistent/program (deleted)".as_ref());
    assert!(gone.unwrap_err().contains("open a new session"));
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
fn the_station_shares_the_sandbox_network_and_holds_no_project_file() {
    let line = arguments("box-station", "box", "/opt/program", (7, 8));
    let has = |wanted: &str| line.iter().any(|each| each == wanted);
    assert!(has("container:box") && has("7:8") && has("--rm") && has("no-new-privileges"));
    let mounts: Vec<&String> = line
        .iter()
        .filter(|each| each.starts_with("type="))
        .collect();
    assert_eq!(mounts.len(), 1);
    assert!(mounts[0].contains("source=/opt/program,") && mounts[0].ends_with("readonly"));
    assert_eq!(line.last().map(String::as_str), Some("station"));
    assert!(has(&image()));
}

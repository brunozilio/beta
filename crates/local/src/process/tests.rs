use crate::shell::Shell;
use crate::testing::Folder;
use sdk::ports::{Process, Shell as _};
use std::time::{Duration, Instant};

fn heard(process: &dyn Process, until: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut text = String::new();
    while !text.contains(until) && Instant::now() < deadline {
        text.push_str(&String::from_utf8_lossy(&process.read(100).unwrap()));
    }
    text
}

#[test]
fn an_open_process_answers_what_it_is_sent_and_waits_for_more() {
    let folder = Folder::new("process-echo");
    let process = Shell::default().open("cat", &folder.text()).unwrap();
    process.write(b"hello\n").unwrap();
    assert_eq!(heard(process.as_ref(), "hello"), "hello\n");
    assert_eq!(process.read(50).unwrap(), Vec::<u8>::new());
    process.write(b"again\n").unwrap();
    assert_eq!(heard(process.as_ref(), "again"), "again\n");
}

#[test]
fn an_open_process_gets_only_the_environment_the_shell_was_given() {
    let folder = Folder::new("process-cleared");
    let shell = Shell::new(vec![("DEMO_KEPT".to_string(), "yes".to_string())]);
    let line = "printf '%s/%s.' \"$DEMO_KEPT\" \"${HOME:-none}\"; cat";
    let process = shell.open(line, &folder.text()).unwrap();
    assert_eq!(heard(process.as_ref(), "."), "yes/none.");
}

#[test]
fn an_open_process_keeps_its_error_output_apart() {
    let folder = Folder::new("process-stderr");
    let shell = Shell::default();
    let process = shell
        .open("echo noise >&2; echo clean", &folder.text())
        .unwrap();
    assert_eq!(heard(process.as_ref(), "clean"), "clean\n");
}

#[test]
fn a_process_that_ends_says_how() {
    let folder = Folder::new("process-ended");
    let process = Shell::default()
        .open("no-such-language-server", &folder.text())
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let error = loop {
        match process.read(100) {
            Err(error) => break error,
            Ok(_) if Instant::now() < deadline => continue,
            Ok(_) => break String::new(),
        }
    };
    assert!(error.contains("status 127"), "{error}");
}

fn group_alive(group: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", "--", &format!("-{group}")])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn dropping_a_process_stops_it_with_its_children() {
    let folder = Folder::new("process-drop");
    let shell = Shell::default();
    for round in 0..100 {
        let written = folder.join(&format!("group-{round}"));
        let command = format!("echo $$ > '{written}'; (sleep 30) & cat");
        let process = shell.open(&command, &folder.text()).unwrap();
        std::thread::sleep(Duration::from_micros(round % 40 * 100));
        drop(process);
        let group = std::fs::read_to_string(&written).unwrap_or_default();
        let group = group.trim();
        assert!(
            group.is_empty() || !group_alive(group),
            "a child of {group} outlived the drop"
        );
    }
}

#[test]
fn a_bad_command_or_folder_is_refused_before_it_starts() {
    let folder = Folder::new("process-bad");
    let shell = Shell::default();
    assert!(shell.open(" ", &folder.text()).is_err());
    assert!(shell.open("cat", &folder.join("nope")).is_err());
}

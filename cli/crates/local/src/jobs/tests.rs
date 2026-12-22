use super::*;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;

fn started(jobs: &Jobs, script: &str) -> String {
    let child = Command::new("sh")
        .args(["-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    jobs.add(script, crate::started::Started::new(child, None))
        .unwrap()
}

fn alive(pid: &str) -> bool {
    let mut probe = Command::new("kill");
    probe.args(["-0", pid]).stderr(Stdio::null());
    probe.status().is_ok_and(|status| status.success())
}

fn until(mut done: impl FnMut() -> bool) -> bool {
    for _ in 0..300 {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn what_a_finished_command_left_behind_is_swept_when_its_exit_is_first_seen() {
    let jobs = Jobs::default();
    let id = started(&jobs, "sleep 60 >/dev/null 2>&1 & echo $!");
    assert!(until(|| jobs.list()[0].exit.is_some()));
    assert!(until(|| jobs.log(&id).unwrap().ends_with('\n')));
    let left = jobs.log(&id).unwrap().trim().to_string();
    assert!(!left.is_empty());
    assert!(until(|| !alive(&left)), "the leftover {left} still runs");
}

#[test]
fn a_command_seen_to_exit_is_forgotten_so_no_later_stop_can_signal_its_number() {
    let jobs = Jobs::default();
    let id = started(&jobs, "exit 3");
    assert!(until(|| jobs.list()[0].exit == Some(3)));
    assert!(held(&jobs.list)[0].child.is_none());
    assert_eq!(jobs.stop(&id).unwrap().exit, Some(3));
    assert!(held(&jobs.list)[0].child.is_none());
    drop(jobs);
}

#[test]
fn a_running_command_is_still_stopped_with_its_whole_group() {
    let jobs = Jobs::default();
    let id = started(&jobs, "sleep 60 >/dev/null 2>&1 & echo $!; sleep 60");
    assert!(until(|| jobs.log(&id).unwrap().ends_with('\n')));
    let inner = jobs.log(&id).unwrap().trim().to_string();
    assert!(alive(&inner));
    assert!(jobs.stop(&id).unwrap().exit.is_some());
    assert!(until(|| !alive(&inner)));
    assert!(held(&jobs.list)[0].child.is_none());
}

#[test]
fn a_log_is_read_in_pieces_by_their_place_and_forgets_only_its_start() {
    let jobs = Jobs::default();
    let line = "yes 0123456789abcdef | head -n 100000";
    let id = started(&jobs, line);
    assert!(until(|| jobs.list()[0].exit.is_some()));
    let total = 1_700_000;
    assert!(until(|| jobs.printed(&id, None).unwrap().end == total));
    let last = jobs.printed(&id, None).unwrap();
    assert_eq!(last.text.len(), Printed::MOST);
    assert!(last.first > 0 && last.end - last.first >= LOGGED as u64);
    let before = jobs.printed(&id, Some(last.from / 17 * 17 - 34)).unwrap();
    assert!(before.text.starts_with("0123456789abcdef\n0123"));
    assert_eq!(jobs.printed(&id, Some(0)).unwrap().from, last.first);
    assert_eq!(jobs.printed(&id, Some(total)).unwrap().text, "");
    assert!(jobs.log(&id).unwrap().len() <= KEPT);
}

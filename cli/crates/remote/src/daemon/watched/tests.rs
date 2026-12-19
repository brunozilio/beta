use super::{KEPT, drained, ended};
use std::process::{Command, Stdio};

fn said(script: &str) -> String {
    let mut child = Command::new("sh")
        .args(["-c", script])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let said = drained(&mut child);
    child.wait().unwrap();
    said
}

#[test]
fn the_end_of_what_a_session_said_on_its_way_out_is_kept() {
    assert_eq!(said("echo 'no such model' >&2"), "no such model");
    let long = said("yes x | head -c 200000 >&2; echo last >&2");
    assert!(long.len() <= KEPT && long.ends_with("last"));
}

#[test]
fn a_session_that_said_nothing_is_still_told_to_have_ended() {
    assert!(
        ended(String::new())
            .unwrap_err()
            .contains("before it started")
    );
    assert_eq!(ended("why".to_string()), Err("why".to_string()));
}

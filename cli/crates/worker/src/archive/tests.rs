use super::{end, member};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn tar_reads_the_members_written_here() {
    let mut tar = Command::new("tar")
        .args(["-xOf", "-", "a/one"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let whole = [member("a/one", b"first\n"), member("b", &[7; 700]), end()].concat();
    tar.stdin.take().unwrap().write_all(&whole).unwrap();
    let ran = tar.wait_with_output().unwrap();
    assert!(ran.status.success());
    assert_eq!(ran.stdout, b"first\n");
}

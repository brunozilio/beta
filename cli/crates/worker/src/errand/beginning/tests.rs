use super::{Beginning, telling};
use local::timing::BEGINS;
use std::cell::RefCell;
use std::io::Write;
use std::process::Command;

fn heard(pieces: &[&[u8]]) -> (Vec<u8>, Vec<u8>) {
    let (marked, mut output) = (RefCell::new(Vec::new()), Vec::new());
    let marks = |mark| marked.borrow_mut().push(mark);
    let mut beginning = Beginning::of(&mut output, &marks);
    for piece in pieces {
        beginning.write_all(piece).unwrap();
    }
    (output, marked.into_inner())
}

#[test]
fn the_mark_is_told_once_and_never_reaches_the_output() {
    let whole = heard(&[b"\x02one\x02", b"\x02two"]);
    assert_eq!(whole, (b"one\x02\x02two".to_vec(), vec![BEGINS]));
    assert_eq!(heard(&[b"", b"\x02", b"one"]).0, b"one");
}

#[test]
fn what_a_worker_says_without_running_the_command_is_kept_whole() {
    assert_eq!(heard(&[b"no image\n"]), (b"no image\n".to_vec(), vec![]));
}

#[test]
fn a_script_tells_that_it_began_and_keeps_its_output_and_status() {
    let script = telling("exec 2>&1; eval \"$1\"");
    let mut line = Command::new("sh");
    line.args(["-c", &script, "sh", "echo one >&2; exit 3"]);
    let done = line.output().unwrap();
    assert_eq!(done.status.code(), Some(3));
    assert_eq!(done.stdout, b"\x02one\n");
}

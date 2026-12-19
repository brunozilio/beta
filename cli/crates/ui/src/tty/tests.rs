use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};

use super::sys::NCCS;
use super::*;

fn all_set() -> Termios {
    Termios {
        iflag: sys::Flag::MAX,
        oflag: sys::Flag::MAX,
        cflag: sys::Flag::MAX,
        lflag: sys::Flag::MAX,
        #[cfg(target_os = "linux")]
        line: 0,
        cc: [0; NCCS],
        ispeed: 0,
        ospeed: 0,
    }
}

#[test]
fn raw_mode_clears_echo_line_buffering_and_signals() {
    let mut settings = all_set();
    make_raw(&mut settings);
    assert_eq!(settings.lflag & (ECHO | ICANON | ISIG | IEXTEN), 0);
    assert_eq!(settings.iflag & (ICRNL | IXON), 0);
    assert_eq!(settings.oflag, sys::Flag::MAX);
    assert_eq!(settings.cflag & CSIZE, CS8);
    assert_eq!(settings.cc[VMIN], 1);
    assert_eq!(settings.cc[VTIME], 0);
}

#[test]
fn a_pipe_is_not_a_terminal_so_raw_mode_is_refused() {
    let mut child = Command::new("sleep")
        .arg("0")
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn sleep");
    let fd = child.stdin.as_ref().map(|pipe| pipe.as_raw_fd());
    let result = enter_raw_on(fd.unwrap_or(-1), "");
    let _ = child.wait();
    assert!(result.is_err());
    assert!(
        result
            .err()
            .unwrap_or_default()
            .contains("interactive terminal")
    );
}

#[test]
fn a_pipe_has_no_window_size() {
    let mut child = Command::new("sleep")
        .arg("0")
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn sleep");
    let fd = child.stdout.as_ref().map(|pipe| pipe.as_raw_fd());
    let size = window_of(fd.unwrap_or(-1));
    let _ = child.wait();
    assert_eq!(size, None);
}

#[test]
fn a_rescue_writes_the_leave_sequences_once_and_only_while_raw_mode_is_on() {
    use std::io::Read;
    let mut child = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn cat");
    let fd = child.stdin.as_ref().map_or(-1, |pipe| pipe.as_raw_fd());
    assert!(!rescue_on(fd));
    arm(-1, sys::blank(), "\x1b[?2004l\x1b[?1049l");
    assert!(rescue_on(fd));
    assert!(!rescue_on(fd));
    arm(-1, sys::blank(), "again");
    assert!(disarm().is_some());
    assert!(!rescue_on(fd));
    drop(child.stdin.take());
    let mut left = String::new();
    let mut out = child.stdout.take().expect("stdout");
    out.read_to_string(&mut left).expect("read");
    let _ = child.wait();
    assert_eq!(left, "\x1b[?2004l\x1b[?1049l");
}

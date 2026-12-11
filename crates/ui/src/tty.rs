#![allow(unsafe_code)]

use std::ffi::{c_int, c_ulong};
use std::io::IsTerminal;

const STDIN: c_int = 0;
const STDOUT: c_int = 1;
const FALLBACK_COLUMNS: usize = 80;
const FALLBACK_ROWS: usize = 24;
const TCSANOW: c_int = 0;

#[cfg(target_os = "macos")]
mod sys {
    use std::ffi::c_ulong;

    pub type Flag = c_ulong;
    pub const NCCS: usize = 20;
    pub const VMIN: usize = 16;
    pub const VTIME: usize = 17;
    pub const TIOCGWINSZ: c_ulong = 0x4008_7468;

    pub const IGNBRK: Flag = 0x1;
    pub const BRKINT: Flag = 0x2;
    pub const PARMRK: Flag = 0x8;
    pub const ISTRIP: Flag = 0x20;
    pub const INLCR: Flag = 0x40;
    pub const IGNCR: Flag = 0x80;
    pub const ICRNL: Flag = 0x100;
    pub const IXON: Flag = 0x200;
    pub const CSIZE: Flag = 0x300;
    pub const PARENB: Flag = 0x1000;
    pub const CS8: Flag = 0x300;
    pub const ECHO: Flag = 0x8;
    pub const ECHONL: Flag = 0x10;
    pub const ICANON: Flag = 0x100;
    pub const ISIG: Flag = 0x80;
    pub const IEXTEN: Flag = 0x400;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Termios {
        pub iflag: Flag,
        pub oflag: Flag,
        pub cflag: Flag,
        pub lflag: Flag,
        pub cc: [u8; NCCS],
        pub ispeed: Flag,
        pub ospeed: Flag,
    }

    pub fn blank() -> Termios {
        Termios {
            iflag: 0,
            oflag: 0,
            cflag: 0,
            lflag: 0,
            cc: [0; NCCS],
            ispeed: 0,
            ospeed: 0,
        }
    }
}

#[cfg(target_os = "linux")]
mod sys {
    use std::ffi::c_ulong;

    pub type Flag = u32;
    pub const NCCS: usize = 32;
    pub const VMIN: usize = 6;
    pub const VTIME: usize = 5;
    pub const TIOCGWINSZ: c_ulong = 0x5413;

    pub const IGNBRK: Flag = 0x1;
    pub const BRKINT: Flag = 0x2;
    pub const PARMRK: Flag = 0x8;
    pub const ISTRIP: Flag = 0x20;
    pub const INLCR: Flag = 0x40;
    pub const IGNCR: Flag = 0x80;
    pub const ICRNL: Flag = 0x100;
    pub const IXON: Flag = 0x400;
    pub const CSIZE: Flag = 0x30;
    pub const PARENB: Flag = 0x100;
    pub const CS8: Flag = 0x30;
    pub const ECHO: Flag = 0x8;
    pub const ECHONL: Flag = 0x40;
    pub const ICANON: Flag = 0x2;
    pub const ISIG: Flag = 0x1;
    pub const IEXTEN: Flag = 0x8000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Termios {
        pub iflag: Flag,
        pub oflag: Flag,
        pub cflag: Flag,
        pub lflag: Flag,
        pub line: u8,
        pub cc: [u8; NCCS],
        pub ispeed: Flag,
        pub ospeed: Flag,
    }

    pub fn blank() -> Termios {
        Termios {
            iflag: 0,
            oflag: 0,
            cflag: 0,
            lflag: 0,
            line: 0,
            cc: [0; NCCS],
            ispeed: 0,
            ospeed: 0,
        }
    }
}

use sys::{
    BRKINT, CS8, CSIZE, ECHO, ECHONL, ICANON, ICRNL, IEXTEN, IGNBRK, IGNCR, INLCR, ISIG, ISTRIP,
    IXON, PARENB, PARMRK, TIOCGWINSZ, Termios, VMIN, VTIME,
};

const INPUT_OFF: sys::Flag = IGNBRK | BRKINT | PARMRK | ISTRIP | INLCR | IGNCR | ICRNL | IXON;
const LOCAL_OFF: sys::Flag = ECHO | ECHONL | ICANON | ISIG | IEXTEN;

#[repr(C)]
struct Winsize {
    row: u16,
    col: u16,
    xpixel: u16,
    ypixel: u16,
}

#[cfg(target_os = "macos")]
type PollCount = std::ffi::c_uint;
#[cfg(not(target_os = "macos"))]
type PollCount = c_ulong;

const POLLIN: i16 = 1;

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: PollCount, timeout: c_int) -> c_int;
    fn tcgetattr(fd: c_int, termios: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, action: c_int, termios: *const Termios) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

pub fn typed_within(timeout_ms: c_int) -> bool {
    let mut watched = PollFd {
        fd: STDIN,
        events: POLLIN,
        revents: 0,
    };
    let ready = unsafe { poll(&mut watched, 1, timeout_ms) };
    ready > 0 && watched.revents != 0
}

pub fn size() -> (usize, usize) {
    window_of(STDOUT)
        .filter(|(_, rows)| *rows > 0)
        .unwrap_or((FALLBACK_COLUMNS, FALLBACK_ROWS))
}

fn window_of(fd: c_int) -> Option<(usize, usize)> {
    let mut size = Winsize {
        row: 0,
        col: 0,
        xpixel: 0,
        ypixel: 0,
    };
    let code = unsafe { ioctl(fd, TIOCGWINSZ, &mut size as *mut Winsize) };
    (code == 0 && size.col > 0).then_some((usize::from(size.col), usize::from(size.row)))
}

fn read_settings(fd: c_int) -> Result<Termios, String> {
    let mut settings = sys::blank();
    if unsafe { tcgetattr(fd, &mut settings) } != 0 {
        return Err(::sys::tr!(
            "cannot read terminal settings: run {} in an interactive terminal",
            ::sys::brand::name()
        ));
    }
    Ok(settings)
}

fn write_settings(fd: c_int, settings: &Termios) -> Result<(), String> {
    if unsafe { tcsetattr(fd, TCSANOW, settings) } != 0 {
        return Err(::sys::tr!("cannot switch the terminal to raw mode").into());
    }
    Ok(())
}

fn make_raw(settings: &mut Termios) {
    settings.iflag &= !INPUT_OFF;
    settings.cflag = (settings.cflag & !(CSIZE | PARENB)) | CS8;
    settings.lflag &= !LOCAL_OFF;
    settings.cc[VMIN] = 1;
    settings.cc[VTIME] = 0;
}

pub struct RawMode {
    fd: c_int,
    saved: Termios,
}

fn enter_raw_on(fd: c_int) -> Result<RawMode, String> {
    let saved = read_settings(fd)?;
    let mut next = saved;
    make_raw(&mut next);
    write_settings(fd, &next)?;
    Ok(RawMode { fd, saved })
}

pub fn enter_raw() -> Result<RawMode, String> {
    enter_raw_on(STDIN)
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = write_settings(self.fd, &self.saved);
    }
}

#[cfg(test)]
mod tests {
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
        let result = enter_raw_on(fd.unwrap_or(-1));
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
}

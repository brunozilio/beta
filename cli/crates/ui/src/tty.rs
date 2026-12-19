#![allow(unsafe_code)]

use std::ffi::{c_int, c_ulong, c_void};
use std::io::IsTerminal;
use std::sync::atomic::{AtomicPtr, Ordering};

const STDIN: c_int = 0;
const STDOUT: c_int = 1;
const FALLBACK_COLUMNS: usize = 80;
const FALLBACK_ROWS: usize = 24;
const TCSANOW: c_int = 0;
const SIGHUP: c_int = 1;
const SIGTERM: c_int = 15;
const DEFAULT: usize = 0;
const IGNORED: usize = 1;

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

unsafe extern "C" {
    fn tcgetattr(fd: c_int, termios: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, action: c_int, termios: *const Termios) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn signal(number: c_int, handler: usize) -> usize;
    fn raise(number: c_int) -> c_int;
    fn write(fd: c_int, bytes: *const c_void, count: usize) -> isize;
}

struct Rescue {
    fd: c_int,
    saved: Termios,
    leave: Box<str>,
}

static RESCUE: AtomicPtr<Rescue> = AtomicPtr::new(std::ptr::null_mut());

fn arm(fd: c_int, saved: Termios, leave: &str) {
    let rescue = Box::new(Rescue {
        fd,
        saved,
        leave: leave.into(),
    });
    RESCUE.store(Box::into_raw(rescue), Ordering::SeqCst);
}

fn disarm() -> Option<&'static Rescue> {
    let armed = RESCUE.swap(std::ptr::null_mut(), Ordering::SeqCst);
    unsafe { armed.as_ref() }
}

fn rescue_on(out: c_int) -> bool {
    let Some(rescue) = disarm() else {
        return false;
    };
    let leave = rescue.leave.as_bytes();
    let _ = unsafe { write(out, leave.as_ptr().cast(), leave.len()) };
    let _ = unsafe { tcsetattr(rescue.fd, TCSANOW, &rescue.saved) };
    true
}

pub fn rescue() -> bool {
    rescue_on(STDOUT)
}

extern "C" fn on_signal(number: c_int) {
    rescue_on(STDOUT);
    let _ = unsafe { signal(number, DEFAULT) };
    let _ = unsafe { raise(number) };
}

pub fn watch_signals() {
    let handler = on_signal as extern "C" fn(c_int) as usize;
    for number in [SIGHUP, SIGTERM] {
        if unsafe { signal(number, handler) } == IGNORED {
            let _ = unsafe { signal(number, IGNORED) };
        }
    }
}

pub fn interactive() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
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
        return Err(::words::tr!(
            "cannot read terminal settings: run {} in an interactive terminal",
            ::sys::brand::name()
        ));
    }
    Ok(settings)
}

fn write_settings(fd: c_int, settings: &Termios) -> Result<(), String> {
    if unsafe { tcsetattr(fd, TCSANOW, settings) } != 0 {
        return Err(::words::tr!("cannot switch the terminal to raw mode").into());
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

fn enter_raw_on(fd: c_int, leave: &str) -> Result<RawMode, String> {
    let saved = read_settings(fd)?;
    let mut next = saved;
    make_raw(&mut next);
    write_settings(fd, &next)?;
    arm(fd, saved, leave);
    Ok(RawMode { fd, saved })
}

pub fn enter_raw(leave: &str) -> Result<RawMode, String> {
    enter_raw_on(STDIN, leave)
}

impl Drop for RawMode {
    fn drop(&mut self) {
        disarm();
        let _ = write_settings(self.fd, &self.saved);
    }
}

#[cfg(test)]
mod tests;

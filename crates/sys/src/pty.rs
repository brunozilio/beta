use std::ffi::{CString, c_char, c_int, c_ulong, c_void};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::process::MAX_OUTPUT;

const SHELL: &str = "/bin/bash";
const COLUMNS: u16 = 120;
const ROWS: u16 = 30;
const SIGKILL: c_int = 9;
#[cfg(target_os = "macos")]
const TIOCSWINSZ: c_ulong = 0x8008_7467;
#[cfg(not(target_os = "macos"))]
const TIOCSWINSZ: c_ulong = 0x5414;
const WNOHANG: c_int = 1;
const READ_SIZE: usize = 8192;
const EXIT_GRACE: Duration = Duration::from_millis(200);
const POLL: Duration = Duration::from_millis(20);

#[repr(C)]
struct WinSize {
    rows: u16,
    cols: u16,
    xpixel: u16,
    ypixel: u16,
}

#[cfg_attr(target_os = "linux", link(name = "util"))]
unsafe extern "C" {
    fn forkpty(
        master: *mut c_int,
        name: *mut c_char,
        termp: *const c_void,
        winp: *const WinSize,
    ) -> c_int;
    fn chdir(path: *const c_char) -> c_int;
    fn execve(path: *const c_char, argv: *const *const c_char, envp: *const *const c_char)
    -> c_int;
    fn _exit(code: c_int) -> !;
    fn kill(pid: c_int, signal: c_int) -> c_int;
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Code(i32),
    Signal,
}

#[derive(Debug)]
pub enum Event {
    Output(Vec<u8>),
    Exited(Status),
    Idle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    TimedOut,
}

#[derive(Debug)]
pub struct Run {
    pub status: Status,
    pub stop: Option<Stop>,
    pub output: String,
}

pub struct Console {
    pid: c_int,
    master: File,
}

pub struct Pty {
    pid: c_int,
    chunks: Receiver<Vec<u8>>,
    status: Option<Status>,
}

pub fn spawn(cwd: &Path, command: &str) -> Result<Pty, String> {
    let argv = [SHELL, "-c", command];
    let envp = environment(&["TERM=dumb", "NO_COLOR=1"])?;
    let (pid, master) = fork_into(cwd, &argv, &envp, (COLUMNS, ROWS))?;
    let (sender, chunks) = mpsc::channel();
    thread::spawn(move || copy_output(File::from(master), sender));
    Ok(Pty {
        pid,
        chunks,
        status: None,
    })
}

pub fn console(
    cwd: &Path,
    argv: &[&str],
    vars: &[&str],
    size: (u16, u16),
) -> Result<(Console, File), String> {
    let mut extra = vec!["TERM=xterm-256color", "COLORTERM=truecolor"];
    extra.extend_from_slice(vars);
    let envp = environment(&extra)?;
    let (pid, master) = fork_into(cwd, argv, &envp, size)?;
    let master = File::from(master);
    let output = master
        .try_clone()
        .map_err(|e| format!("cannot read the terminal: {e}. Open it again."))?;
    Ok((Console { pid, master }, output))
}

fn fork_into(
    cwd: &Path,
    argv: &[&str],
    envp: &[CString],
    (columns, rows): (u16, u16),
) -> Result<(c_int, OwnedFd), String> {
    let program = c_string(argv.first().ok_or("give a program to run")?)?;
    let dir = CString::new(cwd.as_os_str().as_bytes()).map_err(|_| zero_byte())?;
    let argv = argv
        .iter()
        .map(|arg| c_string(arg))
        .collect::<Result<Vec<_>, _>>()?;
    let argv_ptrs = pointers(&argv);
    let envp_ptrs = pointers(envp);
    let size = WinSize {
        rows,
        cols: columns,
        xpixel: 0,
        ypixel: 0,
    };
    let mut master: c_int = -1;
    let pid = unsafe { forkpty(&mut master, ptr::null_mut(), ptr::null(), &size) };
    if pid == 0 {
        exec_child(&program, &dir, &argv_ptrs, &envp_ptrs);
    }
    if pid < 0 {
        return Err(format!(
            "cannot open a pseudo-terminal: {}. Try the command again.",
            io::Error::last_os_error()
        ));
    }
    Ok((pid, unsafe { OwnedFd::from_raw_fd(master) }))
}

pub fn run(
    cwd: &Path,
    command: &str,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<Run, String> {
    let mut pty = spawn(cwd, command)?;
    let deadline = Instant::now() + timeout;
    let mut bytes = Vec::new();
    let mut stop = None;
    let status = loop {
        match pty.poll(POLL) {
            Event::Output(chunk) => bytes.extend(chunk),
            Event::Exited(status) => break status,
            Event::Idle => {}
        }
        if stop.is_none() {
            stop = why_stop(cancel, deadline);
            if stop.is_some() {
                pty.kill();
            }
        }
    };
    bytes.extend(pty.finish());
    Ok(Run {
        status,
        stop,
        output: render(&bytes),
    })
}

fn why_stop(cancel: &AtomicBool, deadline: Instant) -> Option<Stop> {
    if cancel.load(Ordering::Relaxed) {
        Some(Stop::Cancelled)
    } else if Instant::now() >= deadline {
        Some(Stop::TimedOut)
    } else {
        None
    }
}

pub fn render(bytes: &[u8]) -> String {
    let text = crate::screen::render(&String::from_utf8_lossy(bytes));
    fit(text.trim())
}

fn fit(text: &str) -> String {
    if text.len() <= MAX_OUTPUT {
        return text.to_string();
    }
    let mut end = MAX_OUTPUT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[output cut at {MAX_OUTPUT} bytes]", &text[..end])
}

pub fn kill_group(pid: i32) {
    let _ = unsafe { kill(-pid, SIGKILL) };
}

impl Pty {
    pub fn pid(&self) -> i32 {
        self.pid
    }

    pub fn poll(&mut self, wait: Duration) -> Event {
        match self.chunks.recv_timeout(wait) {
            Ok(bytes) => Event::Output(bytes),
            Err(RecvTimeoutError::Timeout) => self.exit_or_idle(),
            Err(RecvTimeoutError::Disconnected) => {
                thread::sleep(wait);
                self.exit_or_idle()
            }
        }
    }

    pub fn kill(&self) {
        kill_group(self.pid);
    }

    pub fn finish(&mut self) -> Vec<u8> {
        let end = Instant::now() + EXIT_GRACE;
        let mut bytes = Vec::new();
        while let Ok(chunk) = self
            .chunks
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            bytes.extend(chunk);
        }
        bytes
    }

    fn exit_or_idle(&mut self) -> Event {
        if self.status.is_none() {
            self.status = wait_child(self.pid, WNOHANG);
        }
        self.status.map_or(Event::Idle, Event::Exited)
    }
}

impl Console {
    pub fn pid(&self) -> i32 {
        self.pid
    }

    pub fn write(&self, bytes: &[u8]) -> Result<(), String> {
        (&self.master)
            .write_all(bytes)
            .map_err(|e| format!("the terminal is closed: {e}. Open a new one."))
    }

    pub fn resize(&self, (columns, rows): (u16, u16)) -> Result<(), String> {
        let size = WinSize {
            rows: rows.max(1),
            cols: columns.max(1),
            xpixel: 0,
            ypixel: 0,
        };
        match unsafe { ioctl(self.master.as_raw_fd(), TIOCSWINSZ, &size) } {
            0 => Ok(()),
            _ => Err(format!(
                "cannot resize the terminal: {}",
                io::Error::last_os_error()
            )),
        }
    }

    pub fn exited(&self) -> Option<Status> {
        wait_child(self.pid, WNOHANG)
    }

    pub fn kill(&self) {
        kill_group(self.pid);
    }
}

fn wait_child(pid: c_int, options: c_int) -> Option<Status> {
    let mut raw: c_int = 0;
    match unsafe { waitpid(pid, &mut raw, options) } {
        0 => None,
        n if n == pid => Some(decode(raw)),
        _ => Some(Status::Signal),
    }
}

fn decode(raw: c_int) -> Status {
    if raw & 0x7f == 0 {
        Status::Code((raw >> 8) & 0xff)
    } else {
        Status::Signal
    }
}

fn copy_output(mut master: File, sender: Sender<Vec<u8>>) {
    let mut buffer = vec![0u8; READ_SIZE];
    loop {
        match master.read(&mut buffer) {
            Ok(0) => return,
            Ok(n) => {
                if sender.send(buffer[..n].to_vec()).is_err() {
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

fn exec_child(path: &CString, dir: &CString, argv: &[*const c_char], envp: &[*const c_char]) -> ! {
    unsafe {
        chdir(dir.as_ptr());
        execve(path.as_ptr(), argv.as_ptr(), envp.as_ptr());
        _exit(127)
    }
}

fn environment(extra: &[&str]) -> Result<Vec<CString>, String> {
    let mut vars: Vec<CString> = std::env::vars_os()
        .filter(|(key, _)| !matches!(key.as_bytes(), b"TERM" | b"NO_COLOR" | b"COLORTERM"))
        .filter_map(|(key, value)| {
            let mut entry = key.into_vec();
            entry.push(b'=');
            entry.extend(value.into_vec());
            CString::new(entry).ok()
        })
        .collect();
    for pair in extra {
        vars.push(c_string(pair)?);
    }
    Ok(vars)
}

fn c_string(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| zero_byte())
}

fn zero_byte() -> String {
    "the command has a zero byte; remove it and call again".to_string()
}

fn pointers(items: &[CString]) -> Vec<*const c_char> {
    items
        .iter()
        .map(|item| item.as_ptr())
        .chain(std::iter::once(ptr::null()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Event, Status, console, render, run, spawn};
    use std::io::Read;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    fn dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("harness-pty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read_until(output: &mut std::fs::File, needle: &str) -> String {
        let mut seen = String::new();
        let mut buffer = [0u8; 256];
        while !seen.contains(needle) {
            let n = output.read(&mut buffer).unwrap();
            assert!(n > 0, "the console closed before {needle:?}: {seen:?}");
            seen.push_str(&String::from_utf8_lossy(&buffer[..n]));
        }
        seen
    }

    #[test]
    fn a_console_takes_input_reports_its_size_and_resizes() {
        let script = "stty size; read line; echo got-$line; stty size; read _";
        let (console, mut output) =
            console(&dir(), &["/bin/sh", "-c", script], &[], (80, 24)).unwrap();
        assert!(read_until(&mut output, "24 80").contains("24 80"));
        console.resize((50, 20)).unwrap();
        console.write(b"hello\r").unwrap();
        assert!(read_until(&mut output, "20 50").contains("got-hello"));
        console.write(b"\r").unwrap();
        std::thread::spawn(move || std::io::copy(&mut output, &mut std::io::sink()));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while console.exited().is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn reports_the_exit_code() {
        let finished = run(
            &dir(),
            "echo out; exit 3",
            Duration::from_secs(5),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(finished.status, Status::Code(3));
        assert_eq!(finished.stop, None);
        assert_eq!(finished.output, "out");
    }

    #[test]
    fn returns_without_waiting_for_a_background_grandchild() {
        let started = Instant::now();
        let finished = run(
            &dir(),
            "sleep 3 & echo started",
            Duration::from_secs(10),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(finished.status, Status::Code(0));
        assert_eq!(finished.output, "started");
    }

    #[test]
    fn kill_ends_the_whole_process_group() {
        let mut pty = spawn(&dir(), "echo go; sleep 5 & sleep 5; wait").unwrap();
        let mut seen = String::new();
        let waited = Instant::now();
        while !seen.contains("go") && waited.elapsed() < Duration::from_secs(3) {
            if let Event::Output(bytes) = pty.poll(Duration::from_millis(20)) {
                seen.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
        pty.kill();
        let started = Instant::now();
        let status = loop {
            match pty.poll(Duration::from_millis(20)) {
                Event::Exited(status) => break status,
                Event::Output(_) | Event::Idle => {}
            }
            assert!(started.elapsed() < Duration::from_secs(3), "not killed");
        };
        assert_eq!(status, Status::Signal);
    }

    #[test]
    fn render_strips_control_codes_and_cuts_long_text() {
        assert_eq!(render(b"\x1b[1mhi\x1b[0m\r\n"), "hi");
        let long = vec![b'x'; 40_000];
        let text = render(&long);
        assert!(text.ends_with("\n[output cut at 30000 bytes]"));
    }
}

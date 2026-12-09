use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);
pub const MAX_OUTPUT: usize = 30_000;

#[derive(Debug)]
pub struct Finished {
    pub code: Option<i32>,
    pub output: String,
}

pub fn run(
    mut command: Command,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<Finished, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start the command: {e}"))?;
    let out = read_in_thread(child.stdout.take());
    let err = read_in_thread(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let stop = loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("cannot wait: {e}"))? {
            break (None, status.code());
        }
        if cancel.load(Ordering::Relaxed) {
            break (Some("was cancelled"), None);
        }
        if Instant::now() >= deadline {
            break (Some("timed out"), None);
        }
        thread::sleep(POLL);
    };
    if stop.0.is_some() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let mut text = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    text.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    let output = cut(text.trim().to_string());
    match stop.0 {
        Some(reason) => Err(format!(
            "Command {reason}. It may have run in part; check before re-running.\n{output}"
        )),
        None => Ok(Finished {
            code: stop.1,
            output,
        }),
    }
}

fn read_in_thread<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    })
}

fn cut(text: String) -> String {
    if text.len() <= MAX_OUTPUT {
        return text;
    }
    let mut end = MAX_OUTPUT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[output cut at {MAX_OUTPUT} bytes]", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::run;
    use std::process::Command;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[test]
    fn captures_output_and_exit_code() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "echo out; echo err >&2; exit 3"]);
        let finished = run(command, Duration::from_secs(5), &AtomicBool::new(false)).unwrap();
        assert_eq!(finished.code, Some(3));
        assert_eq!(finished.output, "out\nerr");
    }

    #[test]
    fn stops_a_command_that_times_out() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "sleep 5"]);
        let err = run(command, Duration::from_millis(100), &AtomicBool::new(false)).unwrap_err();
        assert!(err.starts_with("Command timed out"));
    }
}

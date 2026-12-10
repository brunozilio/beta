use crate::shell::kill_group;
use sdk::ports::Process;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, ChildStdout};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const CHUNK: usize = 8192;
const SETTLE: Duration = Duration::from_millis(10);
const SETTLE_STEPS: usize = 50;

pub struct Opened {
    child: Mutex<Child>,
    input: Mutex<ChildStdin>,
    output: Mutex<Receiver<Vec<u8>>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pump(mut pipe: ChildStdout, sink: Sender<Vec<u8>>) {
    let mut chunk = [0u8; CHUNK];
    while let Ok(count) = pipe.read(&mut chunk) {
        let bytes = chunk.get(..count).unwrap_or_default();
        if count == 0 || sink.send(bytes.to_vec()).is_err() {
            return;
        }
    }
}

impl Opened {
    pub fn new(mut child: Child) -> Result<Opened, String> {
        let (Some(input), Some(pipe)) = (child.stdin.take(), child.stdout.take()) else {
            kill_group(&mut child);
            let _ = child.wait();
            return Err("the process streams could not be opened; try again".to_string());
        };
        let (sink, output) = mpsc::channel();
        thread::spawn(move || pump(pipe, sink));
        Ok(Opened {
            child: Mutex::new(child),
            input: Mutex::new(input),
            output: Mutex::new(output),
        })
    }

    fn ended(&self) -> String {
        let mut child = held(&self.child);
        for _ in 0..SETTLE_STEPS {
            match child.try_wait() {
                Ok(Some(status)) => {
                    return match status.code() {
                        Some(code) => format!("the process ended with status {code}"),
                        None => "the process was killed".to_string(),
                    };
                }
                Ok(None) => thread::sleep(SETTLE),
                Err(_) => break,
            }
        }
        "the process closed its output".to_string()
    }
}

impl Process for Opened {
    fn write(&self, bytes: &[u8]) -> Result<(), String> {
        let mut input = held(&self.input);
        input
            .write_all(bytes)
            .and_then(|()| input.flush())
            .map_err(|error| format!("the process no longer takes input ({error}); start it again"))
    }

    fn read(&self, wait_ms: u64) -> Result<Vec<u8>, String> {
        let output = held(&self.output);
        match output.recv_timeout(Duration::from_millis(wait_ms)) {
            Ok(mut bytes) => {
                while let Ok(more) = output.try_recv() {
                    bytes.extend(more);
                }
                Ok(bytes)
            }
            Err(RecvTimeoutError::Timeout) => Ok(Vec::new()),
            Err(RecvTimeoutError::Disconnected) => Err(self.ended()),
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        let mut child = held(&self.child);
        kill_group(&mut child);
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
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
        let shell = Shell::new(vec![("BETA_KEPT".to_string(), "yes".to_string())]);
        let line = "printf '%s/%s.' \"$BETA_KEPT\" \"${HOME:-none}\"; cat";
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

    #[test]
    fn dropping_a_process_stops_it_with_its_children() {
        let folder = Folder::new("process-drop");
        let marker = folder.join("alive");
        let command = format!("(sleep 1; touch '{marker}') & cat");
        let process = Shell::default().open(&command, &folder.text()).unwrap();
        drop(process);
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!std::path::Path::new(&marker).exists());
    }

    #[test]
    fn a_bad_command_or_folder_is_refused_before_it_starts() {
        let folder = Folder::new("process-bad");
        let shell = Shell::default();
        assert!(shell.open(" ", &folder.text()).is_err());
        assert!(shell.open("cat", &folder.join("nope")).is_err());
    }
}

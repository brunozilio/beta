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
mod tests;

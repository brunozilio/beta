use crate::started::{Started, stop_group, stop_orphans};
use sdk::ports::{Job, Printed, Progress};
use std::io::Read;
use std::process::ChildStdout;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

const KEPT: usize = 100_000;
const LOGGED: usize = 1_000_000;
const SLACK: usize = 250_000;
const CHUNK: usize = 4096;
const STOPPED: i32 = -1;

struct Running {
    id: String,
    command: String,
    child: Option<Started>,
    unread: Arc<Mutex<Vec<u8>>>,
    log: Arc<Mutex<Log>>,
    exit: Option<i32>,
}

impl Running {
    fn exit(&mut self) -> Option<i32> {
        if let Some(child) = self.child.as_mut()
            && let Ok(Some(status)) = child.try_wait()
        {
            self.exit = Some(status.code().unwrap_or(STOPPED));
            stop_orphans(child);
            self.child = None;
        }
        self.exit
    }

    fn progress(&mut self) -> Progress {
        let exit = self.exit();
        let bytes = std::mem::take(&mut *held(&self.unread));
        Progress {
            text: String::from_utf8_lossy(&bytes).into_owned(),
            exit,
        }
    }

    fn stop(&mut self) {
        if self.exit().is_some() {
            return;
        }
        let Some(mut child) = self.child.take() else {
            return;
        };
        let status = stop_group(&mut child).and_then(|status| status.code());
        self.exit = Some(status.unwrap_or(STOPPED));
    }
}

#[derive(Default)]
struct Log {
    first: u64,
    bytes: Vec<u8>,
}

impl Log {
    fn keep(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        if self.bytes.len() > LOGGED + SLACK {
            let excess = self.bytes.len() - LOGGED;
            self.bytes.drain(..excess);
            self.first += excess as u64;
        }
    }
}

#[derive(Default)]
pub struct Jobs {
    list: Mutex<Vec<Running>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn keep(buffer: &Mutex<Vec<u8>>, bytes: &[u8]) {
    let mut kept = held(buffer);
    kept.extend_from_slice(bytes);
    let excess = kept.len().saturating_sub(KEPT);
    kept.drain(..excess);
}

fn pump(mut pipe: ChildStdout, (unread, log): (&Mutex<Vec<u8>>, &Mutex<Log>)) {
    let mut chunk = [0u8; CHUNK];
    while let Ok(count) = pipe.read(&mut chunk) {
        if count == 0 {
            return;
        }
        let bytes = chunk.get(..count).unwrap_or_default();
        keep(unread, bytes);
        held(log).keep(bytes);
    }
}

fn find<'a>(list: &'a mut [Running], id: &str) -> Result<&'a mut Running, String> {
    list.iter_mut().find(|job| job.id == id).ok_or_else(|| {
        format!(
            "no background command has the id {id}; start one with Bash and run_in_background: true"
        )
    })
}

impl Jobs {
    pub fn add(&self, command: &str, mut child: Started) -> Result<String, String> {
        let Some(pipe) = child.stdout.take() else {
            stop_group(&mut child);
            return Err("the command output could not be read; try again".to_string());
        };
        let unread = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::new(Mutex::new(Log::default()));
        let sinks = (Arc::clone(&unread), Arc::clone(&log));
        thread::spawn(move || pump(pipe, (&sinks.0, &sinks.1)));
        let mut list = held(&self.list);
        let id = format!("bg_{}", list.len() + 1);
        list.push(Running {
            id: id.clone(),
            command: command.to_string(),
            child: Some(child),
            unread,
            log,
            exit: None,
        });
        Ok(id)
    }

    pub fn read(&self, id: &str) -> Result<Progress, String> {
        Ok(find(&mut held(&self.list), id)?.progress())
    }

    pub fn stop(&self, id: &str) -> Result<Progress, String> {
        let mut list = held(&self.list);
        let job = find(&mut list, id)?;
        job.stop();
        Ok(job.progress())
    }

    pub fn log(&self, id: &str) -> Result<String, String> {
        let mut list = held(&self.list);
        let log = Arc::clone(&find(&mut list, id)?.log);
        let log = held(&log);
        let last = log.bytes.len().saturating_sub(KEPT);
        let bytes = log.bytes.get(last..).unwrap_or_default();
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    pub fn printed(&self, id: &str, from: Option<u64>) -> Result<Printed, String> {
        let log = Arc::clone(&find(&mut held(&self.list), id)?.log);
        let log = held(&log);
        Ok(Printed::of(&log.bytes, log.first, from))
    }

    pub fn list(&self) -> Vec<Job> {
        held(&self.list)
            .iter_mut()
            .map(|job| Job {
                id: job.id.clone(),
                command: job.command.clone(),
                exit: job.exit(),
            })
            .collect()
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        for job in held(&self.list).iter_mut() {
            job.stop();
        }
    }
}

#[cfg(test)]
mod tests;

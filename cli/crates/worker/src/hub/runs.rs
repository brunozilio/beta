use super::{Hub, Link};
use crate::value::{object, string};
use json::Value;
use std::time::{Duration, Instant};

const MOST: usize = 16 * 1024 * 1024;
const LOOK: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Status(i32),
    Lost,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Said {
    Output(Vec<u8>),
    End(End),
}

pub(super) struct Run {
    pub worker: String,
    pub input: Vec<u8>,
    pub taken: u64,
    pub closed: bool,
    pub output: Vec<u8>,
    pub given: u64,
    pub end: Option<End>,
}

impl Run {
    pub fn of(worker: &str) -> Run {
        Run {
            worker: worker.to_string(),
            input: Vec::new(),
            taken: 0,
            closed: false,
            output: Vec::new(),
            given: 0,
            end: None,
        }
    }

    pub fn crowded(&self) -> bool {
        self.output.len() >= MOST
    }
}

fn killed(id: &str) -> Value {
    object(vec![("do", string("kill")), ("run", string(id))])
}

pub struct Handle {
    pub(super) hub: Hub,
    pub(super) id: String,
}

impl Handle {
    pub fn write(&self, bytes: &[u8]) -> bool {
        let mut held = self.hub.held();
        loop {
            held.sweep();
            let Some(run) = held.runs.get_mut(&self.id).filter(|run| run.end.is_none()) else {
                return false;
            };
            if run.input.len() < MOST {
                run.input.extend_from_slice(bytes);
                self.hub.wake();
                return true;
            }
            held = self.hub.woken(held, LOOK);
        }
    }

    pub fn close(&self) {
        if let Some(run) = self.hub.held().runs.get_mut(&self.id) {
            run.closed = true;
        }
        self.hub.wake();
    }

    pub fn stop(&self) {
        let mut held = self.hub.held();
        if let Some(run) = held.runs.get_mut(&self.id).filter(|run| run.end.is_none()) {
            run.end = Some(End::Lost);
            let worker = run.worker.clone();
            if let Some(link) = held.links.get_mut(&worker) {
                Link::order(link, killed(&self.id));
            }
        }
        self.hub.wake();
    }

    pub fn next(&self, wait: Duration) -> Option<Said> {
        let until = Instant::now() + wait;
        let mut held = self.hub.held();
        loop {
            held.sweep();
            let Some(run) = held.runs.get_mut(&self.id) else {
                return Some(Said::End(End::Lost));
            };
            if !run.output.is_empty() {
                let output = std::mem::take(&mut run.output);
                self.hub.wake();
                return Some(Said::Output(output));
            }
            if let Some(end) = run.end {
                return Some(Said::End(end));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            held = self.hub.woken(held, left.min(LOOK));
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop();
        self.hub.held().runs.remove(&self.id);
    }
}

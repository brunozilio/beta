use crate::trail::Trail;
use commands::Picture;
use json::Value;
use remote::audit::By;
use std::collections::VecDeque;
use std::io::BufRead;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub text: String,
    pub mode: Option<String>,
    pub by: Option<By>,
    pub pictures: Vec<Picture>,
    pub to: Option<String>,
}

#[derive(Default)]
struct Held {
    messages: VecDeque<Message>,
    replies: Vec<(u64, Value)>,
    told: Vec<(u64, Value)>,
    beside: VecDeque<Value>,
    over: bool,
    watched: bool,
    dealing: bool,
    interrupted: bool,
    closed: bool,
    trail: Option<Arc<Trail>>,
    mode: Option<Arc<AtomicUsize>>,
    wanted: Option<usize>,
}

#[derive(Clone, Default)]
pub struct Inbox(Arc<(Mutex<Held>, Condvar)>);

const BESIDE: [&str; 3] = ["look", "end", "tell"];

impl Held {
    fn moved(&mut self, said: &Value) {
        let name = said.get("mode").and_then(Value::as_str).unwrap_or("");
        let Ok(at) = builtin::modes::named(name) else {
            return;
        };
        let queued = self.messages.iter_mut();
        for message in queued.filter(|message| message.mode.is_some()) {
            message.mode = Some(name.to_string());
        }
        match &self.mode {
            Some(mode) => mode.store(at, Ordering::SeqCst),
            None => self.wanted = Some(at),
        }
    }
}

const REPLIES: [&str; 4] = ["permission", "answer", "review", "console"];

#[derive(Debug, Clone, PartialEq)]
pub enum Waited {
    Reply(Value),
    Ended,
    Pending,
}

fn pictured(said: &Value) -> Vec<Picture> {
    let given = said.get("images").and_then(Value::as_array);
    let each = |image: &Value| {
        let part = |name: &str| image.get(name).and_then(Value::as_str);
        Some(Picture {
            media_type: part("type")?.to_string(),
            bytes: encoding::base64::decode(part("data")?).ok()?,
        })
    };
    given.unwrap_or_default().iter().filter_map(each).collect()
}

impl Inbox {
    pub fn reading<R: BufRead + Send + 'static>(reader: R) -> Inbox {
        let inbox = Inbox::default();
        let fed = inbox.clone();
        std::thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                fed.take(&line);
            }
            fed.close();
        });
        inbox
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, held: MutexGuard<'a, Held>) -> MutexGuard<'a, Held> {
        self.0.1.wait(held).unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take(&self, line: &str) {
        let Ok(said) = json::parse(line.trim()) else {
            return;
        };
        let kind = said.get("type").and_then(Value::as_str).unwrap_or("");
        let mut held = self.held();
        match kind {
            "message" => {
                let text = said.get("text").and_then(Value::as_str).unwrap_or("");
                let pictures = pictured(&said);
                if !text.trim().is_empty() || !pictures.is_empty() {
                    let mode = said.get("mode").and_then(Value::as_str);
                    let by = held.trail.as_ref().map(|trail| trail.by());
                    held.messages.push_back(Message {
                        text: text.to_string(),
                        mode: mode.map(str::to_string),
                        by,
                        pictures,
                        to: None,
                    });
                }
            }
            "mode" => return held.moved(&said),
            "interrupt" => held.interrupted = true,
            "by" => {
                if let (Some(trail), Some(by)) = (&held.trail, By::read(&said)) {
                    trail.acting(by);
                }
                return;
            }
            beside if BESIDE.contains(&beside) => held.beside.push_back(said),
            reply if REPLIES.contains(&reply) => {
                if let Some(id) = said.get("id").and_then(Value::as_f64) {
                    held.replies.push((id as u64, said));
                }
            }
            "board" => {
                if let Some(id) = said.get("id").and_then(Value::as_f64) {
                    held.told.push((id as u64, said));
                }
            }
            _ => return,
        }
        drop(held);
        self.0.1.notify_all();
    }

    pub fn trailed(&self, trail: Arc<Trail>) {
        self.held().trail = Some(trail);
    }

    pub fn follow(&self, mode: Arc<AtomicUsize>) {
        let mut held = self.held();
        if let Some(at) = held.wanted.take() {
            mode.store(at, Ordering::SeqCst);
        }
        held.mode = Some(mode);
    }

    pub fn close(&self) {
        self.held().closed = true;
        self.0.1.notify_all();
    }

    pub fn next(&self) -> Option<Message> {
        let mut held = self.held();
        loop {
            if let Some(message) = held.messages.pop_front() {
                held.interrupted = false;
                return Some(message);
            }
            let beside = held.watched && (held.dealing || !held.beside.is_empty());
            if held.closed && !beside {
                return None;
            }
            held = self.wait(held);
        }
    }

    pub fn reply(&self, id: u64) -> Option<Value> {
        self.answered(id, |held| &mut held.replies)
    }

    pub fn told(&self, id: u64) -> Option<Value> {
        self.answered(id, |held| &mut held.told)
    }

    fn answered(
        &self,
        id: u64,
        among: impl Fn(&mut Held) -> &mut Vec<(u64, Value)>,
    ) -> Option<Value> {
        let mut held = self.held();
        loop {
            let all = among(&mut held);
            if let Some(at) = all.iter().position(|(each, _)| *each == id) {
                return Some(all.remove(at).1);
            }
            if held.closed || held.interrupted {
                return None;
            }
            held = self.wait(held);
        }
    }

    pub fn waited(&self, id: u64, within: Duration) -> Waited {
        let held = self.held();
        let (mut held, _) = self
            .0
            .1
            .wait_timeout_while(held, within, |held| {
                !held.closed
                    && !held.interrupted
                    && !held.replies.iter().any(|(each, _)| *each == id)
            })
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = held.replies.iter().position(|(each, _)| *each == id) {
            return Waited::Reply(held.replies.remove(at).1);
        }
        match held.closed || held.interrupted {
            true => Waited::Ended,
            false => Waited::Pending,
        }
    }

    pub fn carry(&self, thread: &str, said: &str) {
        let mut held = self.held();
        let by = held.trail.as_ref().map(|trail| trail.by());
        held.messages.push_back(Message {
            text: said.to_string(),
            mode: None,
            by,
            pictures: Vec::new(),
            to: Some(thread.to_string()),
        });
        drop(held);
        self.0.1.notify_all();
    }

    pub fn beside(&self, within: Duration) -> Option<Value> {
        let held = self.held();
        let waits = |held: &mut Held| !held.over && held.beside.is_empty();
        let held = self.0.1.wait_timeout_while(held, within, waits);
        let (mut held, _) = held.unwrap_or_else(PoisonError::into_inner);
        let said = held.beside.pop_front();
        held.dealing = said.is_some();
        said
    }

    pub fn dealt(&self) {
        self.held().dealing = false;
        self.0.1.notify_all();
    }

    pub fn watched(&self) {
        self.held().watched = true;
    }

    pub fn over(&self) -> bool {
        self.held().over
    }

    pub fn finish(&self) {
        self.held().over = true;
        self.0.1.notify_all();
    }

    pub fn interrupted(&self) -> bool {
        self.held().interrupted
    }
}

#[cfg(test)]
mod tests;

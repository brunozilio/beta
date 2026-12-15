mod message;
mod route;
#[cfg(test)]
mod tests;

pub use message::{Fault, whole};

use json::Value;
use message::{framed, reply_of, request_of};
use route::read_loop;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const LINE_LIMIT: u64 = 256 * 1024 * 1024;
const POLL: Duration = Duration::from_millis(10);

pub type Answer = Result<Value, Fault>;

pub type Serve<'a> = &'a dyn Fn(&str, &Value) -> Answer;

pub type GiveUp<'a> = &'a dyn Fn() -> Option<String>;

pub struct Asked<'a> {
    pub id: u64,
    pub method: &'a str,
    pub params: &'a Value,
}

pub trait Handler: Send + Sync {
    fn handle(&self, peer: &Peer, asked: Asked<'_>) -> Answer;
    fn notified(&self, _method: &str, _params: &Value) {}
}

enum Incoming {
    Answer(Answer),
    Asked {
        id: u64,
        method: String,
        params: Value,
    },
    Closed(String),
}

#[derive(Default)]
struct Pending {
    waiting: HashMap<u64, Sender<Incoming>>,
    closed: Option<String>,
}

pub struct Party {
    pub name: String,
    pub called: String,
    pub advice: String,
}

impl Party {
    pub fn new(name: &str, called: &str, advice: &str) -> Party {
        Party {
            name: name.to_string(),
            called: called.to_string(),
            advice: advice.to_string(),
        }
    }
}

pub struct Peer {
    party: Party,
    writer: Mutex<Box<dyn Write + Send>>,
    next: AtomicU64,
    pending: Mutex<Pending>,
    ended: Condvar,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Peer {
    pub fn start(
        party: Party,
        reader: Box<dyn Read + Send>,
        writer: Box<dyn Write + Send>,
        handler: Arc<dyn Handler>,
    ) -> Arc<Peer> {
        let peer = Arc::new(Peer {
            party,
            writer: Mutex::new(writer),
            next: AtomicU64::new(0),
            pending: Mutex::new(Pending::default()),
            ended: Condvar::new(),
        });
        let weak = Arc::downgrade(&peer);
        let reading = thread::Builder::new().spawn(move || read_loop(&weak, reader, &handler));
        if reading.is_err() {
            peer.close(&peer.stopped());
        }
        peer
    }

    pub fn name(&self) -> &str {
        &self.party.name
    }

    pub fn called(&self) -> &str {
        &self.party.called
    }

    pub fn call(&self, method: &str, params: Value, within: Option<u64>, serve: Serve) -> Answer {
        self.ask(method, params, within, serve, None)
    }

    pub fn call_until(
        &self,
        method: &str,
        params: Value,
        within: Option<u64>,
        serve: Serve,
        give_up: GiveUp,
    ) -> Answer {
        self.ask(method, params, within, serve, Some(give_up))
    }

    fn ask(
        &self,
        method: &str,
        params: Value,
        within: Option<u64>,
        serve: Serve,
        give_up: Option<GiveUp>,
    ) -> Answer {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (sink, mailbox) = mpsc::channel();
        {
            let mut pending = held(&self.pending);
            if let Some(reason) = &pending.closed {
                return Err(Fault::from(reason.clone()));
            }
            pending.waiting.insert(id, sink);
        }
        let sent = self.send(&request_of(id, method, params, within));
        let answer = sent.and_then(|()| self.answer(&mailbox, serve, give_up));
        held(&self.pending).waiting.remove(&id);
        answer
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<(), Fault> {
        self.send(&Value::Object(vec![
            ("method".to_string(), Value::String(method.to_string())),
            ("params".to_string(), params),
        ]))
    }

    fn answer(
        &self,
        mailbox: &Receiver<Incoming>,
        serve: Serve,
        give_up: Option<GiveUp>,
    ) -> Answer {
        loop {
            match self.next(mailbox, give_up) {
                Incoming::Answer(answer) => return answer,
                Incoming::Asked { id, method, params } => {
                    self.reply(id, serve(&method, &params));
                }
                Incoming::Closed(reason) => return Err(Fault::from(reason)),
            }
        }
    }

    fn next(&self, mailbox: &Receiver<Incoming>, give_up: Option<GiveUp>) -> Incoming {
        let Some(give_up) = give_up else {
            return mailbox
                .recv()
                .unwrap_or_else(|_| Incoming::Closed(self.stopped()));
        };
        loop {
            match mailbox.recv_timeout(POLL) {
                Ok(incoming) => return incoming,
                Err(RecvTimeoutError::Disconnected) => return Incoming::Closed(self.stopped()),
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(reason) = give_up() {
                        return Incoming::Closed(reason);
                    }
                }
            }
        }
    }

    fn reply(&self, id: u64, answer: Answer) {
        let _ = self.send(&reply_of(id, answer));
    }

    fn send(&self, message: &Value) -> Result<(), Fault> {
        let mut writer = held(&self.writer);
        let written = writer
            .write_all(framed(message).as_bytes())
            .and_then(|()| writer.flush());
        written.map_err(|_| Fault::from(self.stopped()))
    }

    fn stopped(&self) -> String {
        format!("{} stopped; {}", self.party.called, self.party.advice)
    }

    fn deliver(&self, id: u64, incoming: Incoming) -> bool {
        let pending = held(&self.pending);
        pending
            .waiting
            .get(&id)
            .is_some_and(|sink| sink.send(incoming).is_ok())
    }

    fn close(&self, reason: &str) {
        let mut pending = held(&self.pending);
        pending.closed = Some(reason.to_string());
        for (_, sink) in pending.waiting.drain() {
            let _ = sink.send(Incoming::Closed(reason.to_string()));
        }
        self.ended.notify_all();
    }

    pub fn wait(&self) -> String {
        let mut pending = held(&self.pending);
        loop {
            if let Some(reason) = &pending.closed {
                return reason.clone();
            }
            pending = self
                .ended
                .wait(pending)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

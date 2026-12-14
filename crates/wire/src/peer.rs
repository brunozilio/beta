mod message;
#[cfg(test)]
mod tests;

pub use message::{Fault, whole};

use json::Value;
use message::{answer_of, framed, reply_of, request_of};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::Duration;

const LINE_LIMIT: u64 = 256 * 1024 * 1024;

pub type Answer = Result<Value, Fault>;

pub type Serve<'a> = &'a dyn Fn(&str, &Value) -> Answer;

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
        let answer = sent.and_then(|()| self.answer(&mailbox, serve));
        held(&self.pending).waiting.remove(&id);
        answer
    }

    pub fn ask_within(&self, method: &str, params: Value, limit: Duration) -> Answer {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (sink, mailbox) = mpsc::channel();
        held(&self.pending).waiting.insert(id, sink);
        let sent = self.send(&request_of(id, method, params, None));
        let answer = sent.and_then(|()| match mailbox.recv_timeout(limit) {
            Ok(Incoming::Answer(answer)) => answer,
            Ok(Incoming::Closed(reason)) => Err(Fault::from(reason)),
            Ok(Incoming::Asked { id, .. }) => {
                self.reply(
                    id,
                    Err(Fault::from("the program lends nothing to this call")),
                );
                Err(Fault::from(format!(
                    "{} asked for something while starting",
                    self.party.called
                )))
            }
            Err(_) => Err(Fault::from(format!(
                "{} did not answer {method} within {} seconds",
                self.party.called,
                limit.as_secs()
            ))),
        });
        held(&self.pending).waiting.remove(&id);
        answer
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<(), Fault> {
        self.send(&Value::Object(vec![
            ("method".to_string(), Value::String(method.to_string())),
            ("params".to_string(), params),
        ]))
    }

    fn answer(&self, mailbox: &Receiver<Incoming>, serve: Serve) -> Answer {
        loop {
            match mailbox.recv() {
                Ok(Incoming::Answer(answer)) => return answer,
                Ok(Incoming::Asked { id, method, params }) => {
                    self.reply(id, serve(&method, &params));
                }
                Ok(Incoming::Closed(reason)) => return Err(Fault::from(reason)),
                Err(_) => return Err(Fault::from(self.stopped())),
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

fn read_loop(peer: &Weak<Peer>, reader: Box<dyn Read + Send>, handler: &Arc<dyn Handler>) {
    let mut lines = BufReader::new(reader);
    let mut line = String::new();
    loop {
        line.clear();
        let read = (&mut lines).take(LINE_LIMIT).read_line(&mut line);
        let Some(alive) = peer.upgrade() else {
            return;
        };
        let reason = match read {
            Ok(0) | Err(_) => Some(alive.stopped()),
            Ok(_) if !line.ends_with('\n') => Some(format!(
                "{} sent a message longer than the limit; it was stopped",
                alive.party.called
            )),
            Ok(_) => route(&alive, handler, line.trim()).err(),
        };
        if let Some(reason) = reason {
            alive.close(&reason);
            return;
        }
    }
}

fn route(peer: &Arc<Peer>, handler: &Arc<dyn Handler>, line: &str) -> Result<(), String> {
    if line.is_empty() {
        return Ok(());
    }
    let message = json::parse(line).map_err(|_| {
        format!(
            "{} wrote a line that is not JSON; it must write only protocol messages to its output",
            peer.party.called
        )
    })?;
    let id = message.get("id").and_then(whole);
    let method = message.get("method").and_then(Value::as_str);
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let within = message.get("within").and_then(whole);
    match (id, method, within) {
        (Some(id), None, _) => {
            peer.deliver(id, Incoming::Answer(answer_of(&message)));
        }
        (Some(id), Some(method), Some(within)) => {
            let method = method.to_string();
            let asked = Incoming::Asked { id, method, params };
            if !peer.deliver(within, asked) {
                peer.reply(id, Err(Fault::from("no call is waiting for that request")));
            }
        }
        (Some(id), Some(method), None) => {
            let (asker, handler, method) =
                (Arc::clone(peer), Arc::clone(handler), method.to_string());
            let answering = thread::Builder::new().spawn(move || {
                let asked = Asked {
                    id,
                    method: &method,
                    params: &params,
                };
                asker.reply(id, handler.handle(&asker, asked));
            });
            answered(peer, id, answering.map(drop));
        }
        (None, Some(method), _) => handler.notified(method, &params),
        (None, None, _) => {}
    }
    Ok(())
}

fn answered(peer: &Peer, id: u64, answering: std::io::Result<()>) {
    if answering.is_err() {
        let busy =
            "no thread could be started to answer this request; ask again once fewer are in flight";
        peer.reply(id, Err(Fault::from(busy)));
    }
}

mod callback;
mod env;

pub use env::{Env, classified, encode, header, keyed, model_of, subscription, turn_of};

use sdk::ports::{Chunks, Clock, Head, Http, Random, Reply};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Default)]
pub struct Locked<T>(Mutex<T>);

impl<T> Locked<T> {
    pub fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.borrow()
    }
}

#[derive(Default)]
pub struct FakeHost {
    replies: Locked<VecDeque<(u16, String)>>,
    visits: Locked<VecDeque<(String, String)>>,
    answers: Locked<Vec<Option<(String, String)>>>,
    listeners: Locked<Vec<(u16, String)>>,
    pub sent: Locked<Vec<Sent>>,
    pub opened: Locked<Vec<(String, Option<String>)>>,
    pub waits: Locked<Vec<u64>>,
    pub answered: Locked<Vec<String>>,
    pub asked: Locked<Vec<String>>,
    pub declined: AtomicBool,
    now: AtomicI64,
    count: AtomicU32,
    pub stopped: AtomicBool,
}

impl FakeHost {
    pub fn reply(self, status: u16, body: &str) -> Self {
        self.replies
            .borrow_mut()
            .push_back((status, body.to_string()));
        self
    }

    pub fn visit(self, path: &str, query: &str) -> Self {
        self.visits
            .borrow_mut()
            .push_back((path.to_string(), query.to_string()));
        self
    }

    pub fn at(self, now_ms: i64) -> Self {
        self.now.store(now_ms, Ordering::SeqCst);
        self
    }

    pub fn left(&self) -> usize {
        self.replies.borrow().len()
    }

    pub fn first(&self) -> Sent {
        self.sent.borrow().first().cloned().unwrap_or(Sent {
            method: "",
            url: String::new(),
            headers: Vec::new(),
            body: String::new(),
        })
    }

    fn handle(
        &self,
        method: &'static str,
        url: &str,
        headers: &[(String, String)],
        body: &str,
    ) -> Result<Reply, String> {
        self.sent.borrow_mut().push(Sent {
            method,
            url: url.to_string(),
            headers: headers.to_vec(),
            body: body.to_string(),
        });
        let (status, body) = self
            .replies
            .borrow_mut()
            .pop_front()
            .ok_or("no reply scripted")?;
        Ok(Reply { status, body })
    }
}

impl Http for FakeHost {
    fn post(&self, url: &str, headers: &[(String, String)], body: &str) -> Result<Reply, String> {
        self.handle("POST", url, headers, body)
    }

    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<Reply, String> {
        self.handle("GET", url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &[(String, String)],
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let reply = self.handle("POST", url, headers, body)?;
        let head = Head {
            status: reply.status,
            headers: Vec::new(),
        };
        chunks(&head, reply.body.as_bytes());
        Ok(head)
    }
}

impl Clock for FakeHost {
    fn now_ms(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn sleep(&self, seconds: u64) {
        self.waits.borrow_mut().push(seconds);
    }
}

impl Random for FakeHost {
    fn token(&self, length: usize) -> String {
        let count = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        format!("r{count}x{length}")
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-0000000000aa".to_string()
    }
}

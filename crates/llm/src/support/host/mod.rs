mod callback;
mod env;

pub use env::{Env, classified, encode, header, keyed, model_of, subscription, turn_of};

use sdk::ports::{Chunks, Clock, Head, Http, Random, Reply};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq)]
pub struct Sent {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Default)]
pub struct FakeHost {
    replies: RefCell<VecDeque<(u16, String)>>,
    visits: RefCell<VecDeque<(String, String)>>,
    answers: RefCell<Vec<Option<(String, String)>>>,
    listeners: RefCell<Vec<(u16, String)>>,
    pub sent: RefCell<Vec<Sent>>,
    pub opened: RefCell<Vec<(String, Option<String>)>>,
    pub waits: RefCell<Vec<u64>>,
    pub answered: RefCell<Vec<String>>,
    now: Cell<i64>,
    count: Cell<u32>,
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
        self.now.set(now_ms);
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
        self.now.get()
    }

    fn sleep(&self, seconds: u64) {
        self.waits.borrow_mut().push(seconds);
    }
}

impl Random for FakeHost {
    fn token(&self, length: usize) -> String {
        self.count.set(self.count.get() + 1);
        format!("r{}x{length}", self.count.get())
    }

    fn uuid(&self) -> String {
        "00000000-0000-4000-8000-0000000000aa".to_string()
    }
}

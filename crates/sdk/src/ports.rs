use crate::event::Entry;
use crate::failure::Failure;
use crate::idempotency::fnv1a;
use crate::policy::Tally;
use json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

pub type Headers = [(String, String)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

pub type Chunks<'a> = &'a mut dyn FnMut(&Head, &[u8]) -> bool;

pub trait Http: Send + Sync {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String>;
    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String>;
    fn put(&self, _url: &str, _headers: &Headers, _body: &str) -> Result<Reply, String> {
        Err("this connection does not send PUT".to_string())
    }
    fn post_bytes(&self, _url: &str, _headers: &Headers, _body: &[u8]) -> Result<Reply, String> {
        Err("this connection does not send files".to_string())
    }
    fn post_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        _seconds: u64,
    ) -> Result<Reply, String> {
        self.post(url, headers, body)
    }
    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String>;
    fn stream_within(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        _seconds: u64,
        chunks: Chunks,
    ) -> Result<Head, String> {
        self.stream(url, headers, body, chunks)
    }
}

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn sleep(&self, seconds: u64);
}

pub trait Random: Send + Sync {
    fn token(&self, length: usize) -> String;
    fn uuid(&self) -> String;
    fn fraction(&self) -> f64 {
        let hash = fnv1a(self.token(32).as_bytes());
        let mut mixed = (hash ^ (hash >> 64)) as u64;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;
        (mixed >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub trait Journal: Send + Sync {
    fn read(&self, run: &str) -> Result<Vec<Entry>, String>;
    fn append(&self, run: &str, expected: u64, entries: &[Entry]) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepCall {
    pub run: String,
    pub workflow: String,
    pub version: u32,
    pub node: String,
    pub visit: u32,
    pub attempt: u32,
    pub key: String,
    pub input: Value,
    pub state: Value,
    pub timeout: Option<u64>,
    pub trace: String,
    pub span: String,
}

pub trait Steps: Send + Sync {
    fn run(&self, call: &StepCall) -> Result<Value, Failure>;
    fn cancel(&self, call: &StepCall, why: &Failure);
}

pub trait Breakers: Send + Sync {
    fn get(&self, key: &str) -> Result<Tally, String>;
    fn put(&self, key: &str, tally: &Tally) -> Result<(), String>;
}

#[cfg(test)]
mod tests;

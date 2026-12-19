use crate::workflow::event::Entry;
use crate::workflow::failure::Failure;
use crate::workflow::policy::Tally;
use json::Value;

pub use crate::ports::{Chunks, Clock, Head, Headers, Http, Random, Reply};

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

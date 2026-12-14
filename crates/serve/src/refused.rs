use json::Value;
use sdk::ports::{
    Arrival, Browser, Callback, Entry, Environment, Files, Job, Listening, Output, Progress, Shell,
    Vault,
};

const CHANNEL: &str = "the engine reaches no files, commands or sign-ins of its own; do this in a tool or hook of the channel";

fn refused<T>() -> Result<T, String> {
    Err(CHANNEL.to_string())
}

pub(crate) struct Nothing;

impl Files for Nothing {
    fn read(&self, _path: &str) -> Result<String, String> {
        refused()
    }

    fn write(&self, _path: &str, _text: &str) -> Result<(), String> {
        refused()
    }

    fn append(&self, _path: &str, _text: &str) -> Result<(), String> {
        refused()
    }

    fn list(&self, _folder: &str) -> Result<Vec<Entry>, String> {
        refused()
    }

    fn exists(&self, _path: &str) -> bool {
        false
    }

    fn remove(&self, _path: &str) -> Result<(), String> {
        refused()
    }
}

impl Shell for Nothing {
    fn run_with(
        &self,
        _command: &str,
        _folder: &str,
        _timeout_ms: u64,
        _env: &[(&str, &str)],
    ) -> Result<Output, String> {
        refused()
    }

    fn start(&self, _command: &str, _folder: &str) -> Result<String, String> {
        refused()
    }

    fn read(&self, _id: &str) -> Result<Progress, String> {
        refused()
    }

    fn stop(&self, _id: &str) -> Result<Progress, String> {
        refused()
    }

    fn log(&self, _id: &str) -> Result<String, String> {
        refused()
    }

    fn jobs(&self) -> Vec<Job> {
        Vec::new()
    }
}

impl Vault for Nothing {
    fn get(&self, _name: &str) -> Result<Option<Value>, String> {
        refused()
    }

    fn put(&self, _name: &str, _value: Option<&Value>) -> Result<(), String> {
        refused()
    }
}

impl Browser for Nothing {
    fn open(&self, _url: &str, _code: Option<&str>) -> Result<(), String> {
        refused()
    }
}

impl Callback for Nothing {
    fn listen(&self, _port: u16, _path: &str) -> Result<Listening, String> {
        refused()
    }

    fn next(&self, _listener: usize, _state: &str, _others: &[&str]) -> Result<Arrival, String> {
        refused()
    }

    fn code(&self, _answer: usize) -> Result<String, String> {
        refused()
    }

    fn redirect(&self, _answer: usize, _to: &str) -> Result<(), String> {
        refused()
    }

    fn finish(&self, _answer: usize, _error: Option<&str>) -> Result<(), String> {
        refused()
    }
}

impl Environment for Nothing {
    fn var(&self, _name: &str) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
}

pub type Headers = [(String, String)];

pub trait Http {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String>;
    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String>;
}

pub trait Clock {
    fn now_ms(&self) -> i64;
    fn sleep(&self, seconds: u64);
}

pub trait Random {
    fn token(&self, length: usize) -> String;
    fn uuid(&self) -> String;
}

pub trait Browser {
    fn open(&self, url: &str, code: Option<&str>) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listening {
    pub listener: usize,
    pub redirect: String,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub answer: usize,
    pub path: String,
    pub query: String,
}

pub trait Callback {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String>;
    fn next(&self, listener: usize, state: &str, others: &[&str]) -> Result<Arrival, String>;
    fn code(&self, answer: usize) -> Result<String, String>;
    fn redirect(&self, answer: usize, to: &str) -> Result<(), String>;
    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String>;
}

pub trait Credentials {
    fn load(&self, key: &str) -> Result<Option<String>, String>;
    fn save(&self, key: &str, value: &str) -> Result<(), String>;
    fn remove(&self, key: &str) -> Result<(), String>;
}

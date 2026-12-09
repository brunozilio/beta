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

pub trait Http {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String>;
    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String>;
    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub folder: bool,
}

pub trait Files: Send + Sync {
    fn read(&self, path: &str) -> Result<String, String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    fn append(&self, path: &str, text: &str) -> Result<(), String>;
    fn list(&self, folder: &str) -> Result<Vec<Entry>, String>;
    fn exists(&self, path: &str) -> bool;
    fn remove(&self, path: &str) -> Result<(), String>;
    fn real(&self, path: &str) -> String {
        path.to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub text: String,
}

pub trait Shell: Send + Sync {
    fn run(&self, command: &str, folder: &str, timeout_ms: u64) -> Result<Output, String>;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    pub http: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Launch {
    pub key: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cools_under_pressure: bool,
    pub port: bool,
    pub ready: Option<Ready>,
    pub idle_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub started: bool,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alive {
    pub key: String,
    pub state: String,
    pub busy: bool,
    pub unused_ms: u64,
    pub port: Option<u16>,
}

pub trait Process {
    fn which(&self, command: &str) -> Option<String>;
    fn start(&self, launch: &Launch) -> Result<Started, String>;
    fn status(&self, key: &str) -> Result<String, String>;
    fn stop(&self, key: &str, unused_ms: Option<u64>, wait_ms: u64) -> Result<bool, String>;
    fn list(&self) -> Result<Vec<Alive>, String>;
    fn output(&self, key: &str) -> Result<String, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Archive {
    None,
    Zip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub url: String,
    pub sha256: String,
    pub archive: Archive,
    pub to: Option<String>,
    pub headers: Vec<(String, String)>,
    pub bytes: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Download(Download),
    Run { command: String, args: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub name: String,
    pub program: String,
    pub steps: Vec<Step>,
    pub wait_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub path: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub state: String,
    pub reason: Option<String>,
    pub received: u64,
    pub total: Option<u64>,
    pub files: Vec<Stored>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub state: String,
    pub program: String,
    pub received: u64,
    pub total: Option<u64>,
}

pub trait Installer {
    fn folder(&self) -> String;
    fn private(&self, name: &str) -> Result<String, String>;
    fn list(&self) -> Result<Vec<Item>, String>;
    fn remove(&self, name: &str) -> Result<(), String>;
    fn status(&self, name: &str, program: &str) -> Result<Status, String>;
    fn run(&self, install: &Install) -> Result<Status, String>;
}

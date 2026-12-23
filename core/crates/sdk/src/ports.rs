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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub folder: bool,
}

pub trait Files: Send + Sync {
    fn read(&self, path: &str) -> Result<String, String>;
    fn write(&self, path: &str, text: &str) -> Result<(), String>;
    fn write_private(&self, path: &str, text: &str) -> Result<(), String> {
        self.write(path, text)
    }
    fn write_bytes(&self, path: &str, _bytes: &[u8]) -> Result<(), String> {
        Err(format!(
            "this file system keeps only text, so {path} cannot be written; use one that stores files on this machine"
        ))
    }
    fn read_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        self.read(path).map(String::into_bytes)
    }
    fn append(&self, path: &str, text: &str) -> Result<(), String>;
    fn list(&self, folder: &str) -> Result<Vec<Entry>, String>;
    fn exists(&self, path: &str) -> bool;
    fn remove(&self, path: &str) -> Result<(), String>;
    fn real(&self, path: &str) -> String {
        path.to_string()
    }
    fn alone(&self, path: &str, _wait_ms: u64, _work: &mut dyn FnMut()) -> Result<bool, String> {
        Err(format!(
            "this file system cannot hold {path} for one program at a time; use one that stores files on this machine"
        ))
    }
    fn links(&self, path: &str) -> Result<u64, String> {
        Err(format!(
            "this file system cannot say how many names {path} has; use one that stores files on this machine"
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub command: String,
    pub exit: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub text: String,
    pub exit: Option<i32>,
}

pub trait Process: Send + Sync {
    fn write(&self, bytes: &[u8]) -> Result<(), String>;
    fn read(&self, wait_ms: u64) -> Result<Vec<u8>, String>;
}

pub struct Watch<'a> {
    pub stop: &'a dyn Fn() -> bool,
    pub printed: &'a dyn Fn(&str),
}

pub trait Shell: Send + Sync {
    fn run(&self, command: &str, folder: &str, timeout_ms: u64) -> Result<Output, String> {
        self.run_with(command, folder, timeout_ms, &[])
    }
    fn run_with(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
    ) -> Result<Output, String>;
    fn run_watched(
        &self,
        command: &str,
        folder: &str,
        timeout_ms: u64,
        env: &[(&str, &str)],
        _watch: &Watch,
    ) -> Result<Output, String> {
        self.run_with(command, folder, timeout_ms, env)
    }
    fn start(&self, command: &str, folder: &str) -> Result<String, String>;
    fn start_with(
        &self,
        _command: &str,
        _folder: &str,
        _env: &[(&str, &str)],
    ) -> Result<String, String> {
        Err(
            "this machine cannot hand variables to a background command; use a shell that runs commands locally"
                .to_string(),
        )
    }
    fn read(&self, id: &str) -> Result<Progress, String>;
    fn stop(&self, id: &str) -> Result<Progress, String>;
    fn log(&self, id: &str) -> Result<String, String>;
    fn printed(&self, id: &str, from: Option<u64>) -> Result<Printed, String> {
        Ok(Printed::of(self.log(id)?.as_bytes(), 0, from))
    }
    fn jobs(&self) -> Vec<Job>;
    fn keep(&self, _text: &str) -> Option<String> {
        None
    }
    fn open(&self, _command: &str, _folder: &str) -> Result<Box<dyn Process>, String> {
        Err(
            "this machine does not keep a process open; use a shell that runs commands locally"
                .to_string(),
        )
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
        let hash = crate::hash::fnv1a(self.token(32).as_bytes());
        let mut mixed = (hash ^ (hash >> 64)) as u64;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;
        (mixed >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub trait Environment: Send + Sync {
    fn var(&self, name: &str) -> Option<String>;
}

pub trait Browser: Send + Sync {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handoff {
    pub origin: String,
    pub status: String,
    pub told: String,
    pub path: String,
}

pub trait Callback: Send + Sync {
    fn listen(&self, port: u16, path: &str) -> Result<Listening, String>;
    fn handed(&self, _listener: usize, _handoff: &Handoff) -> Result<String, String> {
        Err("this program cannot take a token handed over by a web page".to_string())
    }
    fn next(&self, listener: usize, state: &str, others: &[&str]) -> Result<Arrival, String>;
    fn code(&self, answer: usize) -> Result<String, String>;
    fn redirect(&self, answer: usize, to: &str) -> Result<(), String>;
    fn confirm(&self, _answer: usize, _text: &str) -> Result<bool, String> {
        Err(
            "this program cannot ask you to confirm a sign-in in the browser; update it and sign in again"
                .to_string(),
        )
    }
    fn finish(&self, answer: usize, error: Option<&str>) -> Result<(), String>;
    fn pasted(&self, _address: &str) -> Result<(), String> {
        Err("this program cannot take the address of a sign-in by hand; finish it in a browser on this computer".to_string())
    }
    fn cancel(&self, _cancelled: bool) {}
    fn cancelled(&self) -> bool {
        false
    }
}

pub trait Vault: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<json::Value>, String>;
    fn put(&self, name: &str, value: Option<&json::Value>) -> Result<(), String>;

    fn renew(&self, name: &str, value: &json::Value) -> Result<(), String> {
        self.put(name, Some(value))
    }

    fn alone(&self, _name: &str, work: &mut dyn FnMut()) -> Result<(), String> {
        work();
        Ok(())
    }
}

mod printed;

pub use printed::Printed;

#[cfg(test)]
mod tests;

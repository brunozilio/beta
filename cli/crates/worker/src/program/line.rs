use crate::value::text;
use json::Value;
use local::http::Http;
use sdk::ports::{Http as _, Reply};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

pub(crate) const PATIENCE: u64 = 45;
const TRIES: usize = 10;
const PAUSE: Duration = Duration::from_secs(2);

pub trait Access: Send + Sync {
    fn token(&self) -> Result<String, String>;

    fn renewed(&self, refused: &str) -> Result<String, String>;
}

pub enum Refused {
    Over,
    Never(String),
    Later(String),
}

pub struct Line {
    base: String,
    access: Arc<dyn Access>,
    renewing: Mutex<()>,
}

impl Line {
    pub fn new(address: &str, access: Arc<dyn Access>) -> Line {
        Line {
            base: format!("{}/api/worker/", address.trim_end_matches('/')),
            access,
            renewing: Mutex::new(()),
        }
    }

    fn headers(token: &str) -> Vec<(String, String)> {
        vec![
            ("Authorization".to_string(), format!("Bearer {token}")),
            ("Content-Type".to_string(), "application/json".to_string()),
        ]
    }

    fn renewed(&self, refused: &str) -> Result<String, Refused> {
        let _one = self.renewing.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self.access.token().map_err(Refused::Never)?;
        match now == refused {
            true => self.access.renewed(refused).map_err(Refused::Never),
            false => Ok(now),
        }
    }

    fn sent(&self, send: impl Fn(&str) -> Result<Reply, String>) -> Result<Value, Refused> {
        let token = self.access.token().map_err(Refused::Never)?;
        let mut reply = send(&token).map_err(Refused::Later)?;
        if reply.status == 401 {
            let token = self.renewed(&token)?;
            reply = send(&token).map_err(Refused::Later)?;
        }
        let told = json::parse(&reply.body).unwrap_or(Value::Null);
        let why = || match text(&told, "error") {
            why if why.is_empty() => format!("the server answered {}", reply.status),
            why => why,
        };
        match reply.status {
            200 => Ok(told),
            410 => Err(Refused::Over),
            400 | 401 | 403 => Err(Refused::Never(why())),
            _ => Err(Refused::Later(why())),
        }
    }

    pub fn ask(&self, what: &str, asked: &Value) -> Result<Value, Refused> {
        let (url, body) = (format!("{}{what}", self.base), asked.to_json());
        self.sent(|token| Http.post_within(&url, &Line::headers(token), &body, PATIENCE))
    }

    pub fn insist(&self, what: &str, asked: &Value) -> Option<Value> {
        self.tried(|| self.ask(what, asked))
    }

    pub fn give(&self, (run, from): (&str, u64), bytes: &[u8]) -> bool {
        let url = format!("{}out?run={run}&from={from}", self.base);
        let give = |token: &str| Http.post_bytes(&url, &Line::headers(token), bytes);
        self.tried(|| self.sent(give)).is_some()
    }

    fn tried(&self, ask: impl Fn() -> Result<Value, Refused>) -> Option<Value> {
        for _ in 0..TRIES {
            match ask() {
                Ok(told) => return Some(told),
                Err(Refused::Later(_)) => thread::sleep(PAUSE),
                Err(_) => return None,
            }
        }
        None
    }
}

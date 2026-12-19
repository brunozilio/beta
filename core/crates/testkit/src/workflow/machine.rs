use crate::workflow::held;
use sdk::workflow::ports::{Chunks, Clock, Head, Headers, Http, Random, Reply};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

pub const NOW_MS: i64 = 1_700_000_000_123;

pub struct TestClock {
    now: AtomicI64,
    slept: Mutex<Vec<u64>>,
}

impl Default for TestClock {
    fn default() -> Self {
        Self::at(NOW_MS)
    }
}

impl TestClock {
    pub fn at(now: i64) -> Self {
        TestClock {
            now: AtomicI64::new(now),
            slept: Mutex::new(Vec::new()),
        }
    }

    pub fn set(&self, now: i64) {
        self.now.store(now, Ordering::SeqCst);
    }

    pub fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn slept(&self) -> Vec<u64> {
        held(&self.slept).clone()
    }
}

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn sleep(&self, seconds: u64) {
        held(&self.slept).push(seconds);
        let ms = i64::try_from(seconds.saturating_mul(1_000)).unwrap_or(i64::MAX);
        self.advance(ms);
    }
}

pub struct SeededRandom {
    state: AtomicU64,
    fractions: Mutex<VecDeque<f64>>,
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

impl SeededRandom {
    pub fn new(seed: u64) -> Self {
        SeededRandom {
            state: AtomicU64::new(seed),
            fractions: Mutex::new(VecDeque::new()),
        }
    }

    pub fn with_fractions(self, fractions: &[f64]) -> Self {
        held(&self.fractions).extend(fractions);
        self
    }

    fn next(&self) -> u64 {
        let step = 0x9e37_79b9_7f4a_7c15;
        let mut mixed = self
            .state
            .fetch_add(step, Ordering::SeqCst)
            .wrapping_add(step);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

impl Random for SeededRandom {
    fn token(&self, length: usize) -> String {
        let pick = |_| char::from(ALPHABET[(self.next() & 63) as usize]);
        (0..length).map(pick).collect()
    }

    fn uuid(&self) -> String {
        let high = self.next();
        let low = self.next();
        let hex = format!("{high:016x}{low:016x}");
        format!(
            "{}-{}-4{}-8{}-{}",
            &hex[..8],
            &hex[8..12],
            &hex[13..16],
            &hex[17..20],
            &hex[20..32]
        )
    }

    fn fraction(&self) -> f64 {
        if let Some(fraction) = held(&self.fractions).pop_front() {
            return fraction;
        }
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

pub type Sent = (String, Vec<(String, String)>, String);

type Said = Result<(Reply, Vec<(String, String)>), String>;

#[derive(Default)]
pub struct ScriptedHttp {
    replies: Mutex<VecDeque<Said>>,
    calls: Mutex<Vec<Sent>>,
}

impl ScriptedHttp {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn says(&self, status: u16, body: &str, headers: &[(&str, &str)]) {
        let reply = Reply {
            status,
            body: body.to_string(),
        };
        let owned = |(name, value): &(&str, &str)| ((*name).to_string(), (*value).to_string());
        let headers = headers.iter().map(owned).collect();
        held(&self.replies).push_back(Ok((reply, headers)));
    }

    pub fn fails(&self, error: &str) {
        held(&self.replies).push_back(Err(error.to_string()));
    }

    pub fn calls(&self) -> Vec<Sent> {
        held(&self.calls).clone()
    }

    fn next(&self, url: &str, headers: &Headers, body: &str) -> Result<(Reply, Head), String> {
        let sent = (url.to_string(), headers.to_vec(), body.to_string());
        held(&self.calls).push(sent);
        let next = held(&self.replies).pop_front();
        let (reply, headers) = next.unwrap_or_else(|| Err("no scripted reply".to_string()))?;
        let head = Head {
            status: reply.status,
            headers,
        };
        Ok((reply, head))
    }
}

impl Http for ScriptedHttp {
    fn post(&self, url: &str, headers: &Headers, body: &str) -> Result<Reply, String> {
        self.next(url, headers, body).map(|(reply, _)| reply)
    }

    fn get(&self, url: &str, headers: &Headers) -> Result<Reply, String> {
        self.post(url, headers, "")
    }

    fn stream(
        &self,
        url: &str,
        headers: &Headers,
        body: &str,
        chunks: Chunks,
    ) -> Result<Head, String> {
        let (reply, head) = self.next(url, headers, body)?;
        chunks(&head, reply.body.as_bytes());
        Ok(head)
    }
}

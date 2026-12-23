use local::http::Http;
use remote::{Answer, Asked};
use sdk::ports::Http as _;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

const PIECE: usize = 128 * 1024;

pub type Hand = Arc<dyn Fn(&str, &str, &AtomicBool) -> (u16, String) + Send + Sync>;

pub struct Lender {
    to: Sender<Answer>,
    from: Receiver<Answer>,
    stops: Mutex<HashMap<u64, Arc<AtomicBool>>>,
    computer: Option<Hand>,
    browser: Option<Hand>,
}

#[derive(Debug, PartialEq, Eq)]
enum Route<'a> {
    Model,
    Computer(&'a str),
    Browser(&'a str),
    Unknown,
}

fn route<'a>(method: &str, path: &'a str) -> Route<'a> {
    let tool = |name: &str| {
        let plain = |byte: u8| byte.is_ascii_lowercase() || byte == b'_';
        !name.is_empty() && name.bytes().all(plain)
    };
    let posted = method == "POST";
    if path.starts_with("/v1/") && !path.contains("..") {
        return Route::Model;
    }
    if let Some(name) = path.strip_prefix("/computer/")
        && posted
        && tool(name)
    {
        return Route::Computer(name);
    }
    if let Some(name) = path.strip_prefix("/browser/")
        && posted
        && tool(name)
    {
        return Route::Browser(name);
    }
    Route::Unknown
}

fn pieces(id: u64, status: u16, mut told: &str, to: &Sender<Answer>) -> Answer {
    while told.len() > PIECE {
        let mut cut = PIECE;
        while !told.is_char_boundary(cut) {
            cut -= 1;
        }
        let (data, rest) = told.split_at(cut);
        let _ = to.send(Answer {
            id,
            status,
            data: data.to_string(),
            done: false,
        });
        told = rest;
    }
    Answer {
        id,
        status,
        data: told.to_string(),
        done: true,
    }
}

fn handed(
    hand: Option<&Hand>,
    asked: &Asked,
    name: &str,
    (to, stop): (&Sender<Answer>, &AtomicBool),
) -> Answer {
    let Some(hand) = hand else {
        return refused(asked.id, "this computer does not offer that");
    };
    let (status, told) = hand(name, &asked.body, stop);
    pieces(asked.id, status, &told, to)
}

fn refused(id: u64, problem: &str) -> Answer {
    Answer {
        id,
        status: 404,
        data: failed(problem),
        done: true,
    }
}

fn url(path: &str) -> String {
    format!("http://{}{path}", super::serve::address())
}

fn failed(problem: &str) -> String {
    let message = json::Value::String(problem.to_string());
    let error = json::Value::Object(vec![("message".to_string(), message)]);
    json::Value::Object(vec![("error".to_string(), error)]).to_json()
}

pub fn lines(kept: &mut Vec<u8>, all: bool) -> String {
    let cut = match all {
        true => kept.len(),
        false => kept
            .iter()
            .rposition(|byte| *byte == b'\n')
            .map_or(0, |at| at + 1),
    };
    let taken: Vec<u8> = kept.drain(..cut).collect();
    String::from_utf8_lossy(&taken).into_owned()
}

fn streamed(asked: &Asked, to: &Sender<Answer>, stop: &AtomicBool) -> Answer {
    let headers = [("Content-Type".to_string(), "application/json".to_string())];
    let (id, mut kept, mut status) = (asked.id, Vec::new(), 0);
    let streamed = Http.stream(
        &url(&asked.path),
        &headers,
        &asked.body,
        &mut |head, bytes| {
            status = head.status;
            kept.extend_from_slice(bytes);
            let data = lines(&mut kept, false);
            let answer = Answer {
                id,
                status,
                data,
                done: false,
            };
            let sent = answer.data.is_empty() || to.send(answer).is_ok();
            sent && !stop.load(Ordering::SeqCst)
        },
    );
    match streamed {
        Ok(head) => Answer {
            id,
            status: head.status,
            data: lines(&mut kept, true),
            done: true,
        },
        Err(problem) => Answer {
            id,
            status: 502,
            data: failed(&problem),
            done: true,
        },
    }
}

fn fetched(asked: &Asked) -> Answer {
    let (status, data) = match Http.get(&url(&asked.path), &[]) {
        Ok(reply) => (reply.status, reply.body),
        Err(problem) => (502, failed(&problem)),
    };
    Answer {
        id: asked.id,
        status,
        data,
        done: true,
    }
}

impl Default for Lender {
    fn default() -> Self {
        let (to, from) = mpsc::channel();
        Lender {
            to,
            from,
            stops: Mutex::default(),
            computer: None,
            browser: None,
        }
    }
}

impl Lender {
    pub fn computing(mut self, hand: Hand) -> Self {
        self.computer = Some(hand);
        self
    }

    pub fn browsing(mut self, hand: Hand) -> Self {
        self.browser = Some(hand);
        self
    }

    fn stops(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Arc<AtomicBool>>> {
        self.stops.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn ask(&self, asked: Asked) {
        let stop = Arc::new(AtomicBool::new(false));
        self.stops().insert(asked.id, Arc::clone(&stop));
        let to = self.to.clone();
        let (computer, browser) = (self.computer.clone(), self.browser.clone());
        thread::spawn(move || {
            let last = match route(&asked.method, &asked.path) {
                Route::Model if asked.method == "GET" => fetched(&asked),
                Route::Model => streamed(&asked, &to, &stop),
                Route::Computer(name) => handed(computer.as_ref(), &asked, name, (&to, &stop)),
                Route::Browser(name) => handed(browser.as_ref(), &asked, name, (&to, &stop)),
                Route::Unknown => refused(asked.id, "nothing on this computer answers that"),
            };
            let _ = to.send(last);
        });
    }

    pub fn unask(&self, id: u64) {
        if let Some(stop) = self.stops().remove(&id) {
            stop.store(true, Ordering::SeqCst);
        }
    }

    pub fn halt(&mut self) {
        for (_, stop) in self.stops().drain() {
            stop.store(true, Ordering::SeqCst);
        }
        (self.to, self.from) = mpsc::channel();
    }

    pub fn answers(&self) -> Vec<Answer> {
        let answers: Vec<Answer> = self.from.try_iter().collect();
        let mut stops = self.stops();
        for answer in answers.iter().filter(|each| each.done) {
            stops.remove(&answer.id);
        }
        answers
    }
}

#[cfg(test)]
mod tests;

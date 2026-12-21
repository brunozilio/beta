use local::http::Http;
use remote::{Answer, Asked};
use sdk::ports::Http as _;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

pub struct Lender {
    to: Sender<Answer>,
    from: Receiver<Answer>,
    stops: Mutex<HashMap<u64, Arc<AtomicBool>>>,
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
        }
    }
}

impl Lender {
    fn stops(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Arc<AtomicBool>>> {
        self.stops.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn ask(&self, asked: Asked) {
        let stop = Arc::new(AtomicBool::new(false));
        self.stops().insert(asked.id, Arc::clone(&stop));
        let to = self.to.clone();
        thread::spawn(move || {
            let last = match asked.method.as_str() {
                "GET" => fetched(&asked),
                _ => streamed(&asked, &to, &stop),
            };
            let _ = to.send(last);
        });
    }

    pub fn unask(&self, id: u64) {
        if let Some(stop) = self.stops().remove(&id) {
            stop.store(true, Ordering::SeqCst);
        }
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

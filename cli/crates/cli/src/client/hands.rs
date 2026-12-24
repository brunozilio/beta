use crate::app::desktop::{self, Question};
use crate::mind::Hand;
use computer::{Consent, Decision, Desk, Wanted};
use json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(100);

pub struct Pending {
    pub asked: Question,
    reply: Sender<Option<usize>>,
    withdrawn: Arc<AtomicBool>,
}

impl Pending {
    pub fn withdrawn(&self) -> bool {
        self.withdrawn.load(Ordering::SeqCst)
    }

    pub fn answer(self, picked: Option<usize>) {
        let _ = self.reply.send(picked);
    }
}

type Asks = Arc<Mutex<Sender<Pending>>>;

fn put(to: &Asks, asked: Question, stop: &AtomicBool) -> Option<usize> {
    let (reply, answer) = mpsc::channel();
    let withdrawn = Arc::new(AtomicBool::new(false));
    let pending = Pending {
        asked,
        reply,
        withdrawn: Arc::clone(&withdrawn),
    };
    let sent = to
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(pending);
    sent.ok()?;
    loop {
        match answer.recv_timeout(LOOK) {
            Ok(picked) => return picked,
            Err(RecvTimeoutError::Timeout) if !stop.load(Ordering::SeqCst) => {}
            Err(_) => {
                withdrawn.store(true, Ordering::SeqCst);
                return None;
            }
        }
    }
}

struct Asking<'a> {
    to: &'a Asks,
    stop: &'a AtomicBool,
}

impl Consent for Asking<'_> {
    fn ask(&self, wanted: &Wanted) -> Decision {
        desktop::decided(put(self.to, desktop::question(wanted), self.stop))
    }
}

type Held = Arc<Mutex<Option<Desk>>>;

pub struct Hands {
    desk: Held,
    browsed: Arc<Mutex<Option<bool>>>,
    to: Asks,
    asked: Receiver<Pending>,
}

impl Default for Hands {
    fn default() -> Self {
        let (to, asked) = mpsc::channel();
        Hands {
            desk: Held::default(),
            browsed: Arc::default(),
            to: Arc::new(Mutex::new(to)),
            asked,
        }
    }
}

impl Hands {
    pub fn pending(&self) -> Option<Pending> {
        self.asked.try_recv().ok()
    }

    pub fn let_go(&self) {
        let mut desk = self.desk.lock().unwrap_or_else(PoisonError::into_inner);
        desk.iter_mut().for_each(Desk::let_go);
    }

    pub fn computing(&self) -> Hand {
        self.computing_with(desktop::desk)
    }

    fn computing_with(&self, made: fn() -> Result<Desk, String>) -> Hand {
        let (desk, to) = (Arc::clone(&self.desk), Arc::clone(&self.to));
        Arc::new(move |name, body, stop| {
            let input = json::parse(body).unwrap_or(Value::Null);
            let consent = Asking { to: &to, stop };
            let mut desk = desk.lock().unwrap_or_else(PoisonError::into_inner);
            if desk.is_none() {
                match made() {
                    Ok(made) => *desk = Some(made),
                    Err(problem) => return (200, computer::encode(&Err(problem))),
                }
            }
            let outcome = match desk.as_mut() {
                Some(desk) => desk.call(name, &input, &consent, stop),
                None => Err("this computer cannot be driven".to_string()),
            };
            (200, computer::encode(&outcome))
        })
    }

    pub fn browsing(&self, home: &Path) -> Hand {
        let home = browser::Home::own(home);
        let (allowed, to) = (Arc::clone(&self.browsed), Arc::clone(&self.to));
        Arc::new(move |name, body, stop| {
            let input = json::parse(body).unwrap_or(Value::Null);
            let mut allowed = allowed.lock().unwrap_or_else(PoisonError::into_inner);
            if allowed.is_none() {
                let picked = put(&to, desktop::browser_question(), stop);
                *allowed = picked.map(|at| at == 0);
            }
            let yes = *allowed == Some(true);
            drop(allowed);
            if !yes {
                return refused("the person did not allow their browser on this computer");
            }
            match browser::relayed::run(&home, (name, &input), stop) {
                Ok(answer) => (200, answer.to_json()),
                Err(problem) => refused(&problem),
            }
        })
    }
}

fn refused(problem: &str) -> (u16, String) {
    let message = Value::String(problem.to_string());
    let error = Value::Object(vec![("message".to_string(), message)]);
    let body = Value::Object(vec![("error".to_string(), error)]);
    (403, body.to_json())
}

#[cfg(test)]
mod tests;

use crate::app::desktop;
use crate::mind::Hand;
use computer::{Consent, Decision, Desk, Wanted};
use json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const LOOK: Duration = Duration::from_millis(100);

pub struct Pending {
    pub wanted: Wanted,
    reply: Sender<Decision>,
}

impl Pending {
    pub fn answer(self, decision: Decision) {
        let _ = self.reply.send(decision);
    }
}

struct Asking<'a> {
    to: &'a Mutex<Sender<Pending>>,
    stop: &'a AtomicBool,
}

impl Consent for Asking<'_> {
    fn ask(&self, wanted: &Wanted) -> Decision {
        let (reply, answer) = mpsc::channel();
        let pending = Pending {
            wanted: wanted.clone(),
            reply,
        };
        let to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
        if to.send(pending).is_err() {
            return Decision::Deny;
        }
        drop(to);
        loop {
            match answer.recv_timeout(LOOK) {
                Ok(decision) => return decision,
                Err(RecvTimeoutError::Timeout) if !self.stop.load(Ordering::SeqCst) => {}
                Err(_) => return Decision::Deny,
            }
        }
    }
}

type Held = Arc<Mutex<Option<Desk>>>;

pub struct Hands {
    desk: Held,
    to: Arc<Mutex<Sender<Pending>>>,
    asked: Receiver<Pending>,
}

impl Default for Hands {
    fn default() -> Self {
        let (to, asked) = mpsc::channel();
        Hands {
            desk: Held::default(),
            to: Arc::new(Mutex::new(to)),
            asked,
        }
    }
}

impl Hands {
    pub fn pending(&self) -> Option<Pending> {
        self.asked.try_recv().ok()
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
}

#[cfg(test)]
mod tests;

use crate::board::Board;
use crate::people::Person;
use json::Value;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const BEAT: Duration = Duration::from_secs(20);

pub enum Heard {
    Said(String),
    Nothing,
    Over,
}

pub struct Stream {
    person: Person,
    events: Receiver<Arc<Value>>,
    beat: Instant,
    opened: bool,
}

impl Stream {
    pub fn next(&mut self, wait: Duration) -> Heard {
        if !self.opened {
            self.opened = true;
            return Heard::Said(": open\n\n".to_string());
        }
        match self.events.recv_timeout(wait) {
            Ok(event) => match self.person.told(&event) {
                Some(told) => Heard::Said(format!("data: {}\n\n", told.to_json())),
                None => Heard::Nothing,
            },
            Err(RecvTimeoutError::Disconnected) => Heard::Over,
            Err(RecvTimeoutError::Timeout) if self.beat.elapsed() >= BEAT => {
                self.beat = Instant::now();
                Heard::Said(": beat\n\n".to_string())
            }
            Err(RecvTimeoutError::Timeout) => Heard::Nothing,
        }
    }
}

impl Board {
    pub fn listen(&self, person: Person) -> Stream {
        Stream {
            person,
            events: self.listeners.listen(),
            beat: Instant::now(),
            opened: false,
        }
    }
}

use crate::board::Board;
use crate::glimpse::glimpse;
use crate::patching::patch;
use crate::people::Person;
use crate::showing::Showing;
use crate::value::{holds, object, string, text};
use crate::web::asked;
use json::Value;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const BEAT: Duration = Duration::from_secs(20);
const BEATS: &str = "event:beat\ndata:{}\n\n";

pub enum Heard {
    Said(String),
    Nothing,
    Over,
}

pub struct Stream {
    person: Person,
    showing: Showing,
    events: Receiver<Arc<Value>>,
    beat: Instant,
    opened: bool,
    brief: bool,
    task: String,
    whole: Option<Value>,
    first: Option<Value>,
}

pub fn brief(query: &str) -> bool {
    asked(query, "brief").is_some()
}

fn said(event: &Value) -> Heard {
    Heard::Said(format!("data: {}\n\n", event.to_json()))
}

impl Stream {
    fn followed(&mut self, card: Value) -> Value {
        let now = self.showing.shown(card);
        let (name, told) = match &self.whole {
            Some(before) => ("patch", patch(before, &now)),
            None => ("whole", now.clone()),
        };
        self.whole = Some(now);
        object(vec![("task", string(&self.task)), (name, told)])
    }

    fn shown(&mut self, event: Value) -> Value {
        if !self.brief || event.get("items").is_none() {
            if holds(event.get("gone")) && text(&event, "id") == self.task {
                self.whole = None;
            }
            return self.showing.shown(event);
        }
        match !self.task.is_empty() && text(&event, "id") == self.task {
            true => self.followed(event),
            false => self.showing.shown(glimpse(&event)),
        }
    }

    pub fn next(&mut self, wait: Duration) -> Heard {
        if !self.opened {
            self.opened = true;
            return Heard::Said(": open\n\n".to_string());
        }
        if let Some(first) = self.first.take() {
            let told = self.followed(first);
            return said(&told);
        }
        if self.beat.elapsed() >= BEAT {
            self.beat = Instant::now();
            return Heard::Said(BEATS.to_string());
        }
        match self.events.recv_timeout(wait) {
            Ok(event) => match self.person.told(&event) {
                Some(told) => said(&self.shown(told)),
                None => Heard::Nothing,
            },
            Err(RecvTimeoutError::Disconnected) => Heard::Over,
            Err(RecvTimeoutError::Timeout) => Heard::Nothing,
        }
    }
}

impl Board {
    pub fn listen(&self, person: Person, query: &str) -> Stream {
        let events = self.listeners.listen();
        let brief = brief(query);
        let task = asked(query, "task").filter(|_| brief).unwrap_or_default();
        let first = self.flow.store.get(&task);
        let first = first.filter(|card| person.sees(card)).map(|card| card.0);
        Stream {
            person,
            showing: Showing::asked(query),
            events,
            beat: Instant::now(),
            opened: false,
            brief,
            task,
            whole: None,
            first,
        }
    }
}

#[cfg(test)]
mod tests;

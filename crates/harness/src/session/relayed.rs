use crate::feed::Feed;
use crate::mail::Mail;
use crate::relay::{Asker, Relay, answer_from, approval, picked_from, questions};
use json::Value;
use sdk::front::Request;
use sdk::ports::Clock;
use sdk::{Answer, Front, Question, Show};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Relayed<'a> {
    pub outer: &'a dyn Front,
    pub relay: Relay<'a>,
    pub mail: Mail<'a>,
    pub feed: Feed<'a>,
    pub clock: &'a dyn Clock,
    pub parent: &'a str,
    pub task: &'a str,
    pub asker: Asker<'a>,
    pub asked: AtomicUsize,
}

impl Relayed<'_> {
    fn gone(&self) -> bool {
        !self.mail.open(self.parent) || self.outer.cancelled() || self.outer.stopped(self.asker.id)
    }

    fn wait(&self, ask: &Value) -> Option<Value> {
        let made = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let name = format!("{}-{made}", self.task);
        self.relay.post(self.parent, &name, ask).ok()?;
        loop {
            if let Some(answer) = self.relay.answer(&name) {
                return Some(answer);
            }
            if self.gone() {
                self.relay.withdraw(self.parent, &name);
                return None;
            }
            self.clock.sleep(1);
        }
    }
}

impl Front for Relayed<'_> {
    fn show(&self, event: &Show) {
        let _ = self.feed.record(self.task, event);
        self.outer.show(event);
    }

    fn approve(&self, request: &Request) -> Answer {
        let ask = approval(&self.asker, request);
        self.wait(&ask)
            .map_or(Answer::No, |said| answer_from(&said))
    }

    fn ask(&self, asked: &[Question]) -> Option<Vec<Vec<String>>> {
        let ask = questions(&self.asker, asked);
        picked_from(&self.wait(&ask)?)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled()
    }

    fn stopped(&self, id: &str) -> bool {
        self.outer.stopped(id)
    }

    fn heard(&self, id: &str) -> Vec<String> {
        if id == self.asker.id {
            self.feed.heard(self.task)
        } else {
            Vec::new()
        }
    }
}

use builtin::background::{
    Asker, Feed, Relay, answer_from, approval, picked_from, questions, sealed,
};
use builtin::mail::Mail;
use json::Value;
use sdk::front::Request;
use sdk::ports::{Clock, Random};
use sdk::{Answer, Front, Question, Show};
use std::sync::atomic::{AtomicUsize, Ordering};

const NONCE_LENGTH: usize = 24;

pub(super) struct Relayed<'a> {
    pub outer: &'a dyn Front,
    pub relay: Relay<'a>,
    pub mail: Mail<'a>,
    pub feed: Feed<'a>,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub parent: &'a str,
    pub task: &'a str,
    pub asker: Asker<'a>,
    pub asked: AtomicUsize,
}

impl Relayed<'_> {
    fn gone(&self) -> bool {
        !self.mail.open(self.parent) || self.outer.cancelled() || self.outer.stopped(self.asker.id)
    }

    fn wait(&self, ask: Value) -> Option<Value> {
        let made = self.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let name = format!("{}-{made}", self.task);
        let nonce = self.random.token(NONCE_LENGTH);
        self.relay
            .post(self.parent, &name, &sealed(ask, &nonce))
            .ok()?;
        loop {
            if let Some(answer) = self.relay.answer(&name, &nonce) {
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
        self.wait(ask).map_or(Answer::No, |said| answer_from(&said))
    }

    fn ask(&self, asked: &[Question]) -> Option<Vec<Vec<String>>> {
        let ask = questions(&self.asker, asked);
        picked_from(&self.wait(ask)?)
    }

    fn cancelled(&self) -> bool {
        self.outer.cancelled()
    }

    fn stopped(&self, id: &str) -> bool {
        self.outer.stopped(id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        match id == self.asker.id {
            true => builtin::prompts::heard(self.feed.heard(self.task)),
            false => None,
        }
    }
}

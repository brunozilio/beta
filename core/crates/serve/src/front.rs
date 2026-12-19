use crate::link::{Link, field, text};
use crate::reach;
use crate::seat::gone;
use crate::show;
use crate::steering::Steering;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use wire::codec::Wire;
use wire::peer::Fault;

pub(crate) struct Remote {
    pub(crate) link: Arc<Link>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) closing: Arc<AtomicBool>,
    pub(crate) attended: bool,
    pub(crate) window: AtomicU64,
    pub(crate) steering: Arc<Steering>,
}

impl Remote {
    pub(crate) fn begin(&self) -> Result<(), Fault> {
        self.cancelled.store(false, Ordering::SeqCst);
        match self.closing.load(Ordering::SeqCst) {
            true => Err(gone()),
            false => Ok(()),
        }
    }

    pub(crate) fn emit(&self, event: Value) {
        self.link
            .notify("session.event", vec![field("event", event)]);
    }
}

impl Front for Remote {
    fn show(&self, event: &Show) {
        let window = self.window.load(Ordering::SeqCst);
        if let Some(said) = show::event(event, window) {
            self.emit(said);
        }
        if let Show::AgentDone { id, .. } = event {
            self.steering.ended(id);
        }
    }

    fn approve(&self, request: &Request) -> Answer {
        if !self.attended {
            return Answer::No;
        }
        let maybe = |given: Option<&str>| given.map_or(Value::Null, text);
        let params = vec![
            field("tool", text(request.tool)),
            field("args", request.args.clone()),
            field("preview", maybe(request.preview)),
            field("reason", maybe(request.reason)),
            field("from", maybe(request.from)),
        ];
        let answer = self.link.call("approve", params, &reach::absent);
        match answer
            .ok()
            .and_then(|said| String::take(&said).ok())
            .as_deref()
        {
            Some("yes") => Answer::Yes,
            _ => Answer::No,
        }
    }

    fn ask(&self, _questions: &[Question]) -> Option<Vec<Vec<String>>> {
        None
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.closing.load(Ordering::SeqCst)
    }

    fn attended(&self) -> bool {
        self.attended
    }

    fn stopped(&self, id: &str) -> bool {
        self.steering.stopped(id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        self.steering.heard(id)
    }
}

#[cfg(test)]
mod tests;

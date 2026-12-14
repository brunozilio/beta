use crate::link::{Link, field, text};
use crate::reach;
use crate::show;
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use wire::codec::Wire;

pub(crate) struct Remote {
    pub(crate) link: Arc<Link>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) attended: bool,
    pub(crate) window: AtomicU64,
}

impl Remote {
    pub(crate) fn emit(&self, event: Value) {
        self.link
            .notify("session.event", vec![field("event", event)]);
    }
}

impl Front for Remote {
    fn show(&self, event: &Show) {
        let window = self.window.load(Ordering::SeqCst);
        self.emit(show::event(event, window));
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
            field("reason", maybe(request.warning)),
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
        self.cancelled.load(Ordering::SeqCst)
    }

    fn attended(&self) -> bool {
        self.attended
    }
}

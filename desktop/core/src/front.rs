use crate::shown::{Asked, Shown};
use sdk::front::{Answer, Front, Question, Request, Show, Verdict};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A decision the engine waits for: its thread blocks until `reply` gets an answer.
#[derive(Debug)]
pub enum Pending {
    Approve {
        tool: String,
        summary: String,
        preview: Option<String>,
        warning: Option<String>,
        reply: Sender<Answer>,
    },
    Ask {
        questions: Vec<Asked>,
        reply: Sender<Option<Vec<Vec<String>>>>,
    },
    Review {
        pages: Vec<(String, String)>,
        reply: Sender<Verdict>,
    },
    /// A screen of the slash commands (/status, /usage, /config…): tabs of
    /// lines; `true` when the person asked to go back to where it came from.
    Sheet {
        tabs: Vec<(String, Vec<String>)>,
        opened: usize,
        reply: Sender<bool>,
    },
}

#[derive(Debug)]
pub enum Update {
    Show(Shown),
    Pending(Pending),
    Busy(bool),
    Clear,
    Replay(Vec<crate::transcript::Item>),
    Menu(Vec<(String, String)>),
    Ended(Result<(), String>),
}

/// The engine's screen: it sends what it shows to the window and waits on
/// the window for every decision.
pub struct DesktopFront {
    out: Mutex<Sender<Update>>,
    wake: Wake,
    stop: Arc<AtomicBool>,
    pub(crate) pictures: Pictures,
}

pub type Pictures = Arc<Mutex<Vec<commands::Picture>>>;

impl DesktopFront {
    pub fn new(out: Sender<Update>, wake: Wake, stop: Arc<AtomicBool>) -> Self {
        DesktopFront {
            out: Mutex::new(out),
            wake,
            stop,
            pictures: Pictures::default(),
        }
    }

    /// Shares the images the window pasted, which the next line sends with it.
    pub fn with_pictures(mut self, pictures: Pictures) -> Self {
        self.pictures = pictures;
        self
    }

    pub fn send(&self, update: Update) {
        if let Ok(out) = self.out.lock() {
            let _ = out.send(update);
        }
        (self.wake)();
    }

    pub(crate) fn wait<T>(&self, make: impl FnOnce(Sender<T>) -> Pending, closed: T) -> T {
        let (reply, answer) = channel();
        self.send(Update::Pending(make(reply)));
        answer.recv().unwrap_or(closed)
    }

    pub(crate) fn asked(&self, questions: Vec<Asked>) -> Option<Vec<Vec<String>>> {
        self.wait(|reply| Pending::Ask { questions, reply }, None)
    }
}

impl Front for DesktopFront {
    fn show(&self, event: &Show) {
        self.send(Update::Show(Shown::from(event)));
    }

    fn approve(&self, request: &Request) -> Answer {
        let make = |reply| Pending::Approve {
            tool: request.tool.to_string(),
            summary: crate::transcript::summary(request.tool, request.args),
            preview: request.preview.map(str::to_string),
            warning: request.warning.map(str::to_string),
            reply,
        };
        self.wait(make, Answer::No)
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        self.asked(questions.iter().map(Asked::from).collect())
    }

    fn review(&self, plan: &str) -> Verdict {
        self.review_pages(&[(String::new(), plan.to_string())])
    }

    fn review_pages(&self, pages: &[(String, String)]) -> Verdict {
        let pages = pages.to_vec();
        self.wait(|reply| Pending::Review { pages, reply }, Verdict::Dismissed)
    }

    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
}

impl cli::embed::Surface for DesktopFront {
    fn turned(&self, busy: bool) {
        if busy {
            self.stop.store(false, Ordering::SeqCst);
        }
        self.send(Update::Busy(busy));
    }
}

#[cfg(test)]
mod tests;

mod catalog;
mod compaction;
mod exchange;
mod history;
mod insights;
mod naming;
mod parts;
mod providers;
mod recap;
mod room;
mod settings;
mod shell;
mod suggest;

pub use insights::Insight;
pub use parts::Parts;

use crate::engine::Threads;
use crate::gate::Gate;
use crate::log::Log;
use crate::mail::Mail;
use crate::saved::Saved;
use sdk::ports::{Browser, Callback, Clock, Files, Http, Random, Shell};
use sdk::{Front, Info, Message, Model, Platform};
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

const DEFAULT_EFFORT: &str = "medium";
const NO_MODEL: &str = "no model is chosen yet; connect a provider and pick a model";

pub struct Host<'a> {
    pub files: &'a dyn Files,
    pub shell: &'a dyn Shell,
    pub front: &'a dyn Front,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub browser: &'a dyn Browser,
    pub callback: &'a dyn Callback,
    pub platform: Platform,
    pub root: String,
    pub home: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub info: Info,
    pub connected: bool,
}

pub struct Session<'a> {
    parts: Parts,
    host: &'a Host<'a>,
    saved: Saved,
    gate: RefCell<Gate>,
    mode: Arc<AtomicUsize>,
    messages: Vec<Message>,
    models: Vec<Model>,
    id: String,
    used: u64,
    ran: Vec<String>,
    threads: RefCell<Threads>,
    insights: insights::Insights,
}

fn effort_of(saved: &Saved) -> &str {
    if saved.effort.is_empty() {
        DEFAULT_EFFORT
    } else {
        &saved.effort
    }
}

fn split(model: &str) -> Result<(&str, &str), String> {
    model.split_once(':').ok_or_else(|| NO_MODEL.to_string())
}

impl<'a> Session<'a> {
    pub fn open(parts: Parts, host: &'a Host<'a>) -> Result<Self, String> {
        parts.check()?;
        let saved = Saved::load(host.files, &format!("{}/config.json", host.home))?;
        let mut session = Session {
            parts,
            host,
            saved,
            gate: RefCell::new(Gate::default()),
            mode: Arc::new(AtomicUsize::new(0)),
            messages: Vec::new(),
            models: Vec::new(),
            id: String::new(),
            used: 0,
            ran: Vec::new(),
            threads: RefCell::new(Threads::default()),
            insights: insights::Insights::default(),
        };
        session.clear();
        Ok(session)
    }

    pub(super) fn save(&self) -> Result<(), String> {
        self.saved
            .save(self.host.files, &format!("{}/config.json", self.host.home))
    }

    pub(super) fn log(&self) -> Log<'a> {
        Log {
            files: self.host.files,
            folder: format!("{}/sessions", self.host.home),
        }
    }

    pub(super) fn mail(&self) -> Mail<'a> {
        Mail {
            files: self.host.files,
            home: &self.host.home,
        }
    }

    pub(super) fn announce(&self) {
        let now = self.host.clock.now_ms();
        let _ = self.mail().present(&self.id, &self.host.root, now);
    }

    pub(super) fn rename(&mut self, id: String) {
        self.mail().absent(&self.id);
        self.id = id;
        self.threads.replace(Threads::default());
        self.announce();
    }

    pub fn clear(&mut self) {
        let host = self.host;
        let id = format!(
            "{:013}-{}",
            host.clock.now_ms().max(0),
            host.random.token(6)
        );
        self.rename(id);
        self.messages.clear();
        self.used = 0;
        self.ran.clear();
        self.parts.begin();
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    pub fn used(&self) -> u64 {
        self.used
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.mail().absent(&self.id);
    }
}

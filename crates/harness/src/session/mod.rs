mod catalog;
mod compaction;
mod exchange;
mod history;
mod parts;
mod providers;
mod room;
mod settings;
mod shell;

pub use parts::Parts;

use crate::log::Log;
use crate::reminders::Watch;
use crate::saved::Saved;
use guardrails::Gate;
use sdk::ports::{Browser, Callback, Clock, Files, Http, Random, Shell};
use sdk::{Front, Guardrail, Info, Message, Model, Platform};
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
    announced: RefCell<Vec<String>>,
    watch: RefCell<Watch>,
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
    pub fn open(
        parts: Parts,
        guardrails: Vec<Box<dyn Guardrail>>,
        host: &'a Host<'a>,
    ) -> Result<Self, String> {
        parts.check()?;
        let saved = Saved::load(host.files, &format!("{}/config.json", host.home))?;
        let mut session = Session {
            parts,
            host,
            saved,
            gate: RefCell::new(Gate::new(guardrails)),
            mode: Arc::new(AtomicUsize::new(0)),
            messages: Vec::new(),
            models: Vec::new(),
            id: String::new(),
            used: 0,
            ran: Vec::new(),
            announced: RefCell::new(Vec::new()),
            watch: RefCell::new(Watch::default()),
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

    pub fn clear(&mut self) {
        let host = self.host;
        self.id = format!(
            "{:013}-{}",
            host.clock.now_ms().max(0),
            host.random.token(6)
        );
        self.messages.clear();
        self.used = 0;
        self.ran.clear();
        self.watch.borrow_mut().clear();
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

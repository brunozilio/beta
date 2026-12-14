mod catalog;
mod command;
mod compaction;
mod detached;
mod exchange;
mod fired;
mod folders;
mod glance;
pub use glance::Glance;
pub use tallies::Tally;
mod history;
mod insights;
mod limits;
mod measured;
mod naming;
mod parts;
mod prompted;
mod providers;
mod recap;
mod relayed;
mod reminding;
mod room;
mod settings;
mod shell;
pub use shell::Ran;
mod suggest;
mod tallies;
mod told;
pub(crate) use told::Told;

pub use insights::Insight;
pub use parts::Parts;

use crate::engine::Threads;
use crate::gate::Gate;
use crate::log::Log;
use crate::mail::Mail;
use crate::relay::Relay;
use crate::saved::Saved;
use crate::spend::{Spend, Spent};
use crate::trace::{Scope, Trace};
use sdk::ports::{
    Browser, Callback, Clock, Environment, Files, Http, Launcher, Random, Shell, Store, Vault,
};
use sdk::{Front, Info, Message, Model, Platform, Tracer};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

const DEFAULT_EFFORT: &str = "low";
const DEFAULT_SMALL_EFFORT: &str = "low";
const NO_MODEL: &str = "no model is chosen yet; connect a provider and pick a model";

pub struct Host<'a> {
    pub files: &'a dyn Files,
    pub store: &'a dyn Store,
    pub vault: &'a dyn Vault,
    pub shell: &'a dyn Shell,
    pub front: &'a dyn Front,
    pub http: &'a dyn Http,
    pub clock: &'a dyn Clock,
    pub random: &'a dyn Random,
    pub browser: &'a dyn Browser,
    pub callback: &'a dyn Callback,
    pub tracer: Option<&'a dyn Tracer>,
    pub launcher: Option<&'a dyn Launcher>,
    pub env: &'a dyn Environment,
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
    gate: Mutex<Gate>,
    mode: Arc<AtomicUsize>,
    messages: Vec<Message>,
    models: Vec<Model>,
    id: String,
    used: u64,
    ran: Vec<String>,
    commanded: Option<String>,
    threads: Mutex<Threads>,
    spend: Arc<Mutex<Spend>>,
    insights: insights::Insights,
    told: told::Told,
    folders: Vec<String>,
    message: Scope,
    background: bool,
    hooked: fired::Hooked,
}

fn effort_of(saved: &Saved) -> &str {
    if saved.effort.is_empty() {
        DEFAULT_EFFORT
    } else {
        &saved.effort
    }
}

fn small_effort_of(saved: &Saved) -> &str {
    if saved.small_effort.is_empty() {
        DEFAULT_SMALL_EFFORT
    } else {
        &saved.small_effort
    }
}

fn split(model: &str) -> Result<(&str, &str), String> {
    model.split_once(':').ok_or_else(|| NO_MODEL.to_string())
}

impl<'a> Session<'a> {
    pub fn open(parts: Parts, host: &'a Host<'a>) -> Result<Self, String> {
        parts.check()?;
        let saved = Saved::load(host.store, host.vault)?;
        let mut session = Session {
            parts,
            host,
            saved,
            gate: Mutex::new(Gate::default()),
            mode: Arc::new(AtomicUsize::new(0)),
            messages: Vec::new(),
            models: Vec::new(),
            id: String::new(),
            used: 0,
            ran: Vec::new(),
            commanded: None,
            threads: Mutex::new(Threads::default()),
            spend: Arc::new(Mutex::new(Spend::default())),
            insights: insights::Insights::default(),
            told: told::Told::fresh(),
            folders: Vec::new(),
            message: Scope::default(),
            background: false,
            hooked: fired::Hooked::default(),
        };
        session.lend()?;
        if session.saved.secrets_in_config {
            session.save()?;
        }
        let config = session.saved.value();
        for reminder in &session.parts.reminders {
            reminder.configure(&config);
        }
        if let Some(veil) = &session.parts.veil {
            veil.configure(&config);
        }
        session.clear();
        Ok(session)
    }

    pub(super) fn save(&self) -> Result<(), String> {
        self.saved.keep_secrets(self.host.vault)?;
        let config = self.saved.value();
        self.host.store.save_config(&config)?;
        for guardrail in &self.parts.guardrails {
            guardrail.configure(&config);
        }
        for reminder in &self.parts.reminders {
            reminder.configure(&config);
        }
        if let Some(veil) = &self.parts.veil {
            veil.configure(&config);
        }
        Ok(())
    }

    pub(super) fn log(&self) -> Log<'a> {
        Log {
            store: self.host.store,
        }
    }

    pub(super) fn mail(&self) -> Mail<'a> {
        Mail {
            files: self.host.files,
            home: &self.host.home,
        }
    }

    pub(super) fn relay(&self) -> Relay<'a> {
        Relay {
            files: self.host.files,
            home: &self.host.home,
        }
    }

    pub(super) fn announce(&self) {
        let now = self.host.clock.now_ms();
        let task = self.parts.task();
        let _ = self
            .mail()
            .present(&self.id, &self.host.root, now, task.as_deref());
    }

    fn closed(&self) {
        self.ended();
        self.mail()
            .idle(&self.id, "has exited", &self.letter_name());
        match self.messages.is_empty() {
            true => self.mail().forget(&self.id),
            false => self.mail().close(&self.id, self.host.clock.now_ms()),
        }
    }

    pub(super) fn letter_name(&self) -> String {
        let now = self.host.clock.now_ms().max(0);
        format!("{now:013}-{}", self.host.random.token(6))
    }

    pub(super) fn rename(&mut self, id: String) {
        self.closed();
        *runtime::held(&self.spend) = Spend::new(self.log().spending(&id));
        self.id = id;
        self.hooked = fired::Hooked::default();
        *runtime::held(&self.threads) = Threads::default();
        self.announce();
    }

    pub fn add_hooks(&mut self, listed: &json::Value) -> Result<(), String> {
        let more = crate::hooks::parse(Some(listed))
            .map_err(|error| format!("the hooks of the workspace: {error}"))?;
        self.saved.hooks.extend(more);
        Ok(())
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
        self.commanded = None;
        self.told = told::Told::fresh();
        self.told.widened = self.folders.clone();
        self.parts.begin();
        self.fire(&sdk::hook::Event::SessionStart { resumed: false });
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

    pub fn spend(&self) -> Spend {
        runtime::held(&self.spend).clone()
    }

    pub fn calls(&self) -> usize {
        runtime::held(&self.spend).count()
    }

    pub fn spent_since(&self, from: usize) -> Spent {
        runtime::held(&self.spend).since(from)
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.closed();
        let _ = Trace::new(self.host, &self.id).export();
    }
}

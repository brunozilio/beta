use crate::asks::{halted, pending};
use crate::board::Board;
use crate::card::Card;
use crate::events::pending_dialog;
use crate::machine::now;
use crate::people::Person;
use crate::store::write_whole;
use crate::value::{figure, object, string, text, whole};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

mod automatic;
mod serving;

pub(crate) use serving::held_back;

const KEPT: &str = "update.json";
const MINUTE: u64 = 60_000;
const LAPSE: u64 = 3 * MINUTE;
const UNFINISHED: &str = "The last update did not finish.";
const CANCELLED: &str = "cancelled";
const HURRY: &str = "now";
const DONE: &str = "ok";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Latest {
    pub tag: String,
    pub news: Vec<String>,
}

pub trait Updates: Send + Sync {
    fn current(&self) -> String;

    fn newest(&self) -> Result<Latest, String>;

    fn ready(&self) -> bool;

    fn ask(&self) -> Result<(), String>;
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Quiet,
    Waiting,
    Installing,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Wish {
    #[default]
    Unsaid,
    Hurry,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Idle,
    Night,
}

#[derive(Clone)]
struct Kept {
    on: bool,
    when: When,
    offset: i64,
    tried: String,
    at: u64,
}

struct Held {
    phase: Phase,
    wish: Wish,
    until: u64,
    sessions: usize,
    told: Value,
    problem: String,
    newest: String,
    news: Vec<String>,
    unread: String,
    looked: u64,
    due: u64,
    holding: bool,
    kept: Kept,
}

pub struct Updating {
    port: OnceLock<Arc<dyn Updates>>,
    file: PathBuf,
    held: Mutex<Held>,
}

impl Kept {
    fn load(file: &Path) -> Kept {
        let read = std::fs::read_to_string(file).unwrap_or_default();
        let kept = json::parse(&read).unwrap_or(Value::Null);
        Kept {
            on: kept.get("on") == Some(&Value::Bool(true)),
            when: When::named(text(&kept, "when")).unwrap_or(When::Idle),
            offset: whole(&kept, "offset").unwrap_or(0),
            tried: text(&kept, "tried").to_string(),
            at: whole(&kept, "at").map_or(0, |at| at.max(0) as u64),
        }
    }

    fn save(&self, file: &Path) -> Result<(), String> {
        let value = object(vec![
            ("on", Value::Bool(self.on)),
            ("when", string(self.when.name())),
            ("offset", Value::Number(self.offset as f64)),
            ("tried", string(&self.tried)),
            ("at", figure(self.at)),
        ]);
        write_whole(file, &value.to_json())
    }
}

impl When {
    fn named(name: &str) -> Option<When> {
        [When::Idle, When::Night]
            .into_iter()
            .find(|when| when.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            When::Idle => "idle",
            When::Night => "night",
        }
    }
}

impl Held {
    fn ended(&mut self, why: &str) {
        if self.phase != Phase::Quiet {
            self.problem = why.to_string();
        }
        self.phase = Phase::Quiet;
        self.wish = Wish::Unsaid;
    }

    fn began(&mut self, now: u64) {
        self.phase = Phase::Waiting;
        self.wish = Wish::Unsaid;
        self.until = now + LAPSE;
        self.sessions = 0;
        self.problem = String::new();
    }

    fn tried(&mut self, now: u64) {
        self.kept.tried = self.newest.clone();
        self.kept.at = now;
    }

    fn value(&self, left: usize) -> Value {
        match self.phase {
            Phase::Quiet => Value::Null,
            Phase::Waiting => object(vec![
                ("phase", string("waiting")),
                ("waiting", figure(left as u64)),
            ]),
            Phase::Installing => object(vec![("phase", string("installing"))]),
        }
    }
}

impl Updating {
    pub fn open(data: &Path) -> Updating {
        let file = data.join(KEPT);
        let held = Held {
            phase: Phase::Quiet,
            wish: Wish::Unsaid,
            until: 0,
            sessions: 0,
            told: Value::Null,
            problem: String::new(),
            newest: String::new(),
            news: Vec::new(),
            unread: String::new(),
            looked: 0,
            due: 0,
            holding: false,
            kept: Kept::load(&file),
        };
        Updating {
            port: OnceLock::new(),
            file,
            held: Mutex::new(held),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stepped(&self, (step, sessions): (&str, usize), left: usize) -> String {
        let mut held = self.held();
        let goes = matches!(step, "waiting" | "installing");
        if goes && held.wish == Wish::Cancel {
            held.wish = Wish::Unsaid;
            return CANCELLED.to_string();
        }
        match (step, held.phase) {
            ("waiting", Phase::Installing) => return "0".to_string(),
            ("waiting", phase) => {
                if phase == Phase::Quiet {
                    held.began(now());
                }
                held.until = now() + LAPSE;
                held.sessions = sessions;
                return match held.wish {
                    Wish::Hurry => HURRY.to_string(),
                    _ => left.to_string(),
                };
            }
            ("installing", _) => {
                held.phase = Phase::Installing;
                held.until = now() + LAPSE;
            }
            ("failed", _) => held.ended(UNFINISHED),
            _ => held.ended(""),
        }
        DONE.to_string()
    }

    fn lapsed(&self, now: u64) {
        let mut held = self.held();
        if (held.phase != Phase::Quiet || held.wish != Wish::Unsaid) && held.until < now {
            held.ended(UNFINISHED);
        }
    }

    fn quiet(&self) -> bool {
        self.held().phase == Phase::Quiet
    }
}

fn answered_by_a_person(card: &Card) -> bool {
    let asks = card.is("state", "waiting") && (halted(card) || pending(card, None).is_some());
    asks || pending_dialog(card.items())
}

impl Board {
    pub fn updated_by(&self, port: Arc<dyn Updates>) {
        let _ = self.updating.port.set(port);
    }

    pub fn updates(&self, step: &str, sessions: usize) -> String {
        let left = self.working_but(answered_by_a_person) + sessions;
        let begins = step == "waiting" && self.updating.quiet();
        let said = self.updating.stepped((step, sessions), left);
        if begins && said != CANCELLED {
            (self.noted)(&Person::server(), "update start", &[]);
        }
        self.settles();
        said
    }

    pub fn locked(&self) -> bool {
        !self.updating.quiet()
    }

    fn settles(&self) {
        let left = match self.updating.quiet() {
            true => 0,
            false => self.working_but(answered_by_a_person),
        };
        let mut held = self.updating.held();
        let left = left + held.sessions;
        let told = held.value(left);
        if told != held.told {
            self.flow
                .store
                .tell(object(vec![("updating", told.clone())]));
            held.told = told;
        }
        let paused = held.phase != Phase::Quiet || held.holding;
        let was = self.flow.lanes.pause(paused);
        drop(held);
        if was != paused {
            self.flow.admits();
        }
    }

    pub(crate) fn updating_now(&self) -> Value {
        self.updating.held().told.clone()
    }
}

#[cfg(test)]
mod tests;

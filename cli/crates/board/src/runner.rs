use crate::agents::Agents;
use crate::card::Card;
use crate::dialogs::message;
use crate::events::{Folded, fold};
pub use crate::heeding::Heed;
use crate::jobs::{Looks, lost};
use crate::machine::{Programs, now};
use crate::people::Person;
use crate::queue::Sending;
use crate::serving::NEEDS;
use crate::snippet::placed;
use crate::starting::begun;
use crate::store::Store;
use crate::tally;
use crate::value::{figure, string, text};
use crate::{making, mapping};
use json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Instant;

const ARGUMENT: usize = 100_000;

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub prompt: String,
    pub mode: String,
    pub effort: String,
    pub model: String,
    pub tiers: Vec<String>,
    pub images: Vec<Value>,
}

impl Turn {
    fn line(&self) -> String {
        let mut fields = vec![
            ("type", string("message")),
            ("text", string(&self.prompt)),
            ("mode", string(&self.mode)),
        ];
        if !self.images.is_empty() {
            fields.push(("images", Value::Array(self.images.clone())));
        }
        message(fields)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Ended {
    pub folded: Folded,
    pub ok: bool,
    pub line: String,
}

pub(crate) struct Live {
    pub(crate) number: u64,
    pub(crate) input: Option<Sender<String>>,
    pub(crate) pid: u32,
    pub(crate) folded: Folded,
    pub(crate) waiting: usize,
    pub(crate) idle: Option<Instant>,
    pub(crate) model: String,
    pub(crate) effort: String,
    pub(crate) tiers: Vec<String>,
    pub(crate) chosen: Option<(String, String)>,
    pub(crate) console: bool,
    pub(crate) outdated: bool,
    pub(crate) lines: VecDeque<String>,
    pub(crate) carrying: Option<String>,
}

impl Live {
    pub(crate) fn write(&self, line: String) -> bool {
        let input = self.input.as_ref();
        input.is_some_and(|input| input.send(line).is_ok())
    }
}

pub struct Runner {
    pub(crate) store: Store,
    pub(crate) program: PathBuf,
    pub(crate) programs: Programs,
    live: Mutex<HashMap<String, Live>>,
    heed: OnceLock<Weak<dyn Heed>>,
    pub(crate) counter: AtomicU64,
    pub(crate) stopping: AtomicBool,
    people: Mutex<HashMap<String, Person>>,
    pub(crate) looks: Looks,
    pub(crate) agents: Agents,
    pub(crate) sending: Sending,
    pub(crate) picking: Sending,
}

type Reply = Vec<(&'static str, Value)>;

pub fn commanded(line: &str) -> bool {
    line.trim_start().starts_with(['/', '!'])
}

impl Runner {
    pub fn new(store: Store, program: &Path, programs: Programs) -> Arc<Runner> {
        Arc::new(Runner {
            store,
            program: program.to_path_buf(),
            programs,
            live: Mutex::new(HashMap::new()),
            heed: OnceLock::new(),
            counter: AtomicU64::new(0),
            stopping: AtomicBool::new(false),
            people: Mutex::new(HashMap::new()),
            looks: Looks::default(),
            agents: Agents::default(),
            sending: Sending::default(),
            picking: Sending::default(),
        })
    }

    pub fn heeded_by(&self, heed: Weak<dyn Heed>) {
        let _ = self.heed.set(heed);
    }

    pub(crate) fn heed(&self) -> Option<Arc<dyn Heed>> {
        self.heed.get().and_then(Weak::upgrade)
    }

    pub(crate) fn live(&self) -> MutexGuard<'_, HashMap<String, Live>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn person(&self, id: &str) -> Person {
        let people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        people.get(id).cloned().unwrap_or_else(Person::server)
    }

    pub fn acting(&self, id: &str, person: &Person) {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        let former = people.insert(id.to_string(), person.clone());
        drop(people);
        if former.as_ref() != Some(person) {
            self.introduced(id, person);
        }
    }

    pub(crate) fn introduced(&self, id: &str, person: &Person) {
        let mut line = vec![("type", string("by"))];
        line.extend(person.by());
        if let Some(live) = self.live().get(id) {
            live.write(message(line));
        }
    }

    pub fn running(&self, id: &str) -> bool {
        let state = self.store.edit(id, |card| card.is("state", "running"));
        state.unwrap_or(false)
    }

    pub fn alive(&self, id: &str) -> bool {
        self.live().contains_key(id)
    }

    pub fn signal(&self, pid: u32) {
        let line = ["kill", "-TERM", &pid.to_string()];
        self.programs.run(&line, Path::new("/"));
    }

    pub fn send(self: &Arc<Self>, id: &str, turn: &Turn) -> Result<(), String> {
        let running = self.running(id);
        let mut live = self.live();
        let stale = live.get(id).is_some_and(|live| {
            let other = (&live.model, &live.effort) != (&turn.model, &turn.effort);
            let other = other || live.tiers != turn.tiers;
            live.input.is_none() || (!running && (other || live.outdated))
        });
        let former = if stale { live.remove(id) } else { None };
        if former.is_some() {
            self.agents.lost(id);
        }
        self.store.change(id, |card| {
            if former.is_some() {
                lost(card);
            }
            if !running {
                card.set("startedAt", figure(now()));
            }
            begun(card);
            card.say(NEEDS, "");
            card.say("state", "running");
            card.say("mode", &turn.mode);
        });
        if let Some(live) = live.get_mut(id) {
            live.idle = None;
            live.folded = Folded::default();
            live.lines.push_back(turn.prompt.clone());
            live.waiting += 1;
            live.write(turn.line());
            return Ok(());
        }
        drop(live);
        if let Some(former) = former {
            self.signal(former.pid);
        }
        if turn.images.is_empty() && turn.prompt.len() <= ARGUMENT {
            return self.spawn(id, turn, true);
        }
        let quiet = Turn {
            prompt: String::new(),
            images: Vec::new(),
            ..turn.clone()
        };
        self.spawn(id, &quiet, true)?;
        if let Some(live) = self.live().get_mut(id) {
            live.lines = VecDeque::from([turn.prompt.clone()]);
            live.write(turn.line());
        }
        Ok(())
    }

    pub fn open(self: &Arc<Self>, id: &str, turn: &Turn) -> Result<(), String> {
        if self.alive(id) {
            return Ok(());
        }
        self.spawn(id, turn, false)
    }

    pub(crate) fn chose(&self, live: (&str, u64), event: &Value) {
        let now = (
            text(event, "model").to_string(),
            text(event, "effort").to_string(),
        );
        let before = self.with_live(live, |live| live.chosen.replace(now.clone()));
        if before.flatten().is_none_or(|before| before == now) {
            return;
        }
        let Some(heed) = self.heed() else {
            return;
        };
        if let Some(tiers) = heed.chose(live.0, (&now.0, &now.1)) {
            self.with_live(live, |live| {
                (live.model, live.effort, live.tiers) = (now.0, now.1, tiers);
            });
        }
    }

    pub fn answer(&self, id: &str, asked: i64, mut reply: Vec<(&str, Value)>) -> bool {
        reply.push(("id", Value::Number(asked as f64)));
        let live = self.live();
        live.get(id).is_some_and(|live| live.write(message(reply)))
    }

    pub(crate) fn run_of(&self, id: &str) -> u64 {
        self.live().get(id).map_or(0, |live| live.number)
    }

    pub(crate) fn answers(&self, run: (&str, u64), asked: i64, mut reply: Reply) -> bool {
        reply.push(("id", Value::Number(asked as f64)));
        self.with_live(run, |live| live.write(message(reply))) == Some(true)
    }

    pub(crate) fn with_live<T>(
        &self,
        (id, number): (&str, u64),
        work: impl FnOnce(&mut Live) -> T,
    ) -> Option<T> {
        let mut live = self.live();
        let found = live.get_mut(id).filter(|live| live.number == number);
        found.map(work)
    }

    pub(crate) fn forget(&self, (id, number): (&str, u64)) -> Option<Live> {
        let mut live = self.live();
        live.get(id).filter(|live| live.number == number)?;
        live.remove(id)
    }

    pub(crate) fn folded(&self, id: &str, folded: &mut Folded, event: &Value) -> bool {
        let work = |card: &mut Card| {
            let root = PathBuf::from(card.text("worktree"));
            let told = card.items_with(|items| {
                let told = fold(items, event, folded);
                if told && text(event, "type") == "tool_result" {
                    placed(items, &root);
                    mapping::heard(items, event, folded);
                    making::heard(items, event, folded);
                }
                told
            });
            tally::kept(card, event) || told
        };
        self.store.edit(id, work).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;

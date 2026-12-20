use crate::card::Card;
use crate::dialogs::message;
use crate::events::{Folded, fold};
use crate::machine::{Programs, now};
use crate::people::Person;
use crate::reading;
use crate::snippet::place;
use crate::store::Store;
use crate::value::{figure, object, string, text};
use json::Value;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread;
use std::time::Instant;

const PLACED: usize = 6;

#[derive(Debug, Clone, Default)]
pub struct Turn {
    pub prompt: String,
    pub mode: String,
    pub effort: String,
    pub model: String,
}

#[derive(Debug, Clone, Default)]
pub struct Ended {
    pub folded: Folded,
    pub ok: bool,
    pub line: String,
}

pub trait Heed: Send + Sync {
    fn asked(&self, _id: &str, _ask: &Value) -> bool {
        false
    }

    fn turned(&self, _id: &str, _ended: &Ended) {}

    fn offered(&self, _event: &Value) {}

    fn chose(&self, _id: &str, _chosen: (&str, &str)) -> bool {
        false
    }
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
    pub(crate) chosen: Option<(String, String)>,
    pub(crate) console: bool,
    pub(crate) lines: VecDeque<String>,
}

impl Live {
    pub(crate) fn write(&self, line: String) -> bool {
        let input = self.input.as_ref();
        input.is_some_and(|input| input.send(line).is_ok())
    }
}

pub struct Runner {
    pub(crate) store: Store,
    program: PathBuf,
    pub(crate) programs: Programs,
    live: Mutex<HashMap<String, Live>>,
    heed: OnceLock<Weak<dyn Heed>>,
    counter: AtomicU64,
    people: Mutex<HashMap<String, Person>>,
}

fn placed(items: &mut [Value], root: &Path) {
    let latest = items.iter_mut().rev().take(PLACED);
    for item in latest.filter(|item| item.get("place").is_none()) {
        place(item, root);
    }
}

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
            people: Mutex::new(HashMap::new()),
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

    fn person(&self, id: &str) -> Person {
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

    fn introduced(&self, id: &str, person: &Person) {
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
            let other = live.model != turn.model || live.effort != turn.effort;
            live.input.is_none() || (!running && other)
        });
        let former = if stale { live.remove(id) } else { None };
        self.store.change(id, |card| {
            if !running {
                card.set("startedAt", figure(now()));
            }
            card.say("state", "running");
            card.say("mode", &turn.mode);
        });
        if let Some(live) = live.get_mut(id) {
            live.idle = None;
            live.folded = Folded::default();
            live.lines.push_back(turn.prompt.clone());
            live.waiting += 1;
            live.write(message(vec![
                ("type", string("message")),
                ("text", string(&turn.prompt)),
                ("mode", string(&turn.mode)),
            ]));
            return Ok(());
        }
        drop(live);
        if let Some(former) = former {
            self.signal(former.pid);
        }
        self.spawn(id, turn, true)
    }

    pub fn open(self: &Arc<Self>, id: &str, turn: &Turn) -> Result<(), String> {
        if self.alive(id) {
            return Ok(());
        }
        self.spawn(id, turn, false)
    }

    fn spawn(self: &Arc<Self>, id: &str, turn: &Turn, waits: bool) -> Result<(), String> {
        let card = self.store.get(id).ok_or("no such task")?;
        let by = self.person(id);
        let mut command = self.programs.command(&self.program.to_string_lossy());
        command
            .args(["-p", &turn.prompt])
            .args(["--output-format", "jsonl", "--input-format", "jsonl"])
            .args(["--permission-mode", &turn.mode])
            .current_dir(card.text("worktree"));
        let session = card.text("session");
        if !session.is_empty() {
            command.args(["--resume", session]);
        }
        if !turn.effort.is_empty() {
            command.args(["--effort", &turn.effort]);
        }
        command.arg("--trust-workspace");
        command.args(["--by", &object(by.by()).to_json()]);
        if !turn.model.is_empty() {
            command.args(["--model", &turn.model]);
        }
        let started = reading::started(command)?;
        let number = self.counter.fetch_add(1, Ordering::SeqCst);
        let lines = waits.then(|| turn.prompt.clone());
        let live = Live {
            number,
            input: Some(started.input.clone()),
            pid: started.child.id(),
            folded: Folded::default(),
            waiting: usize::from(waits),
            idle: None,
            model: turn.model.clone(),
            effort: turn.effort.clone(),
            chosen: None,
            console: false,
            lines: lines.into_iter().collect(),
        };
        self.live().insert(id.to_string(), live);
        let now = self.person(id);
        if now != by {
            self.introduced(id, &now);
        }
        let (runner, id) = (Arc::clone(self), id.to_string());
        thread::spawn(move || reading::read(&runner, (&id, number), started));
        Ok(())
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
        if heed.chose(live.0, (&now.0, &now.1)) {
            self.with_live(live, |live| {
                (live.model, live.effort) = now;
            });
        }
    }

    pub fn answer(&self, id: &str, asked: i64, mut reply: Vec<(&str, Value)>) -> bool {
        reply.push(("id", Value::Number(asked as f64)));
        let live = self.live();
        live.get(id).is_some_and(|live| live.write(message(reply)))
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
            card.items_with(|items| {
                let told = fold(items, event, folded);
                if told && text(event, "type") == "tool_result" {
                    placed(items, &root);
                }
                told
            })
        };
        self.store.edit(id, work).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;

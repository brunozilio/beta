use crate::program::line::PATIENCE;
use crate::spec::{DRAFT, Spec};
use crate::value::{figure, object, string};
use json::Value;
use local::sandbox::Posture;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod answering;
mod runs;

pub use answering::Answer;
use runs::Run;
pub use runs::{End, Handle, Said};

const ALIVE: Duration = Duration::from_secs(PATIENCE + 15);
const ORDERS: usize = 1_000;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub id: String,
    pub name: String,
    pub link: String,
    pub cores: u64,
    pub memory: u64,
    pub processor: u64,
    pub used: u64,
    pub lacks: String,
    pub knows: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    Gone,
    Old(String),
}

struct Link {
    seen: Seen,
    boot: String,
    gone: bool,
    at: Instant,
    next: u64,
    orders: VecDeque<(u64, Value)>,
}

#[derive(Default)]
struct Held {
    links: HashMap<String, Link>,
    runs: HashMap<String, Run>,
    count: u64,
}

#[derive(Clone, Default)]
pub struct Hub(Arc<(Mutex<Held>, Condvar)>);

fn began() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(1, |since| since.as_millis() as u64)
}

impl Link {
    fn alive(&self) -> bool {
        !self.gone && self.at.elapsed() < ALIVE
    }

    fn order(&mut self, order: Value) {
        if self.orders.len() >= ORDERS {
            self.orders.pop_front();
        }
        self.next = self.next.saturating_add(1);
        self.orders.push_back((self.next, order));
    }
}

impl Held {
    fn lose(&mut self, gone: impl Fn(&Run) -> bool) {
        for run in self.runs.values_mut().filter(|run| gone(run)) {
            run.end = run.end.or(Some(End::Lost));
        }
    }

    fn sweep(&mut self) {
        let alive = |id: &str| self.links.get(id).is_some_and(Link::alive);
        let gone: Vec<String> = self
            .runs
            .values()
            .map(|run| run.worker.clone())
            .filter(|id| !alive(id))
            .collect();
        if !gone.is_empty() {
            self.lose(|run| gone.contains(&run.worker));
        }
    }
}

impl Hub {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn woken<'a>(&'a self, held: MutexGuard<'a, Held>, wait: Duration) -> MutexGuard<'a, Held> {
        let waited = self.0.1.wait_timeout(held, wait);
        waited.unwrap_or_else(PoisonError::into_inner).0
    }

    fn wake(&self) {
        self.0.1.notify_all();
    }

    pub fn online(&self) -> Vec<Seen> {
        let held = self.held();
        let alive = held.links.values().filter(|link| link.alive());
        alive.map(|link| link.seen.clone()).collect()
    }

    pub fn dismiss(&self, id: &str) {
        let mut held = self.held();
        if let Some(link) = held.links.get_mut(id) {
            link.gone = true;
        }
        held.lose(|run| run.worker == id);
        self.wake();
    }

    pub fn forget(&self, task: &str) {
        let order = object(vec![("do", string("drop")), ("task", string(task))]);
        let mut held = self.held();
        for link in held.links.values_mut() {
            link.order(order.clone());
        }
        self.wake();
    }

    pub fn open(&self, worker: &str, spec: &Spec) -> Result<Handle, Closed> {
        let mut held = self.held();
        if held.count == 0 {
            held.count = began();
        }
        held.count += 1;
        let id = held.count.to_string();
        let link = held.links.get_mut(worker).filter(|link| link.alive());
        let link = link.ok_or(Closed::Gone)?;
        let knows = link.seen.knows.iter().any(|each| each == DRAFT);
        if spec.posture == Posture::Draft && !knows {
            return Err(Closed::Old(format!(
                "{} cannot run a prototype: it runs an older version of the program, or its Docker is older than 26; update them on that machine and connect it again",
                link.seen.name
            )));
        }
        link.order(object(vec![
            ("do", string("run")),
            ("run", string(&id)),
            ("spec", spec.value()),
        ]));
        held.runs.insert(id.clone(), Run::of(worker));
        self.wake();
        Ok(Handle {
            hub: self.clone(),
            id,
        })
    }

    fn listed(link: &Link) -> Value {
        let each = |(at, order): &(u64, Value)| {
            object(vec![("at", figure(*at)), ("order", order.clone())])
        };
        Value::Array(link.orders.iter().map(each).collect())
    }
}

#[cfg(test)]
mod tests;

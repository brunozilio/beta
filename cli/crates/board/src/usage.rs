use crate::board::Board;
use crate::crew::Workers;
use crate::machine::now;
use crate::people::Person;
use crate::routes::{Told, refuse};
use crate::store::Store;
use crate::value::{figure, object, set, string, within};
use json::Value;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

const KEPT: usize = 61;
const WHOLE: f64 = 100.0;

pub type Share = (u64, u64);

pub struct Glance {
    pub memory: Result<Share, String>,
    pub ticks: Result<Share, String>,
    pub cores: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contained {
    pub name: String,
    pub task: String,
    pub memory: u64,
    pub processor: f64,
}

pub trait Gauges: Send + Sync {
    fn glance(&self) -> Glance;

    fn disk(&self) -> Result<Share, String>;

    fn containers(&self) -> Result<Vec<Contained>, String>;
}

struct Point {
    at: u64,
    memory: Option<f64>,
    processor: Option<f64>,
}

#[derive(Default)]
struct Past {
    points: VecDeque<Point>,
    sampled: Option<Share>,
    looked: Option<(Share, f64)>,
}

#[derive(Default)]
pub struct Usage {
    gauges: OnceLock<Arc<dyn Gauges>>,
    past: Mutex<Past>,
}

fn share((used, total): Share) -> Option<f64> {
    (total > 0).then(|| used as f64 / total as f64 * WHOLE)
}

fn spent(before: Option<Share>, now: Share) -> Option<f64> {
    let (busy, total) = before?;
    share((now.0.checked_sub(busy)?, now.1.checked_sub(total)?))
}

fn number(given: Option<f64>) -> Value {
    given.map_or(Value::Null, |given| {
        Value::Number((given * 10.0).round() / 10.0)
    })
}

fn problem(why: &str) -> Value {
    object(vec![("problem", string(why))])
}

fn amount(found: Result<Share, String>) -> Value {
    match found {
        Ok((used, total)) => object(vec![("used", figure(used)), ("total", figure(total))]),
        Err(why) => problem(&why),
    }
}

fn contained(each: &Contained) -> Vec<(&'static str, Value)> {
    vec![
        ("memory", figure(each.memory)),
        ("processor", number(Some(each.processor))),
    ]
}

fn heaviest(all: &mut [(u64, Value)]) {
    all.sort_by_key(|(memory, _)| std::cmp::Reverse(*memory));
}

fn split(found: &[Contained], store: &Store, person: &Person) -> (Value, Value) {
    let (mut tasks, mut others) = (Vec::new(), Vec::new());
    let mut met: Vec<&str> = Vec::new();
    for each in found {
        let card = store.get(&each.task).filter(|card| person.sees(card));
        let Some(card) = card else {
            let mut fields = vec![("name", string(&each.name))];
            fields.extend(contained(each));
            others.push((each.memory, object(fields)));
            continue;
        };
        if met.contains(&each.task.as_str()) {
            continue;
        }
        met.push(&each.task);
        let own = found.iter().filter(|other| other.task == each.task);
        let whole = own.fold((0, 0.0), |(memory, processor), other| {
            (memory + other.memory, processor + other.processor)
        });
        let named = |name| (name, string(card.text(name)));
        let mut fields: Vec<_> = ["id", "title", "column"].map(named).into();
        fields.push(("memory", figure(whole.0)));
        fields.push(("processor", number(Some(whole.1))));
        tasks.push((whole.0, object(fields)));
    }
    heaviest(&mut tasks);
    heaviest(&mut others);
    let values = |all: Vec<(u64, Value)>| all.into_iter().map(|(_, value)| value).collect();
    (Value::Array(values(tasks)), Value::Array(values(others)))
}

impl Usage {
    fn past(&self) -> MutexGuard<'_, Past> {
        self.past.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn sample(&self) {
        let Some(gauges) = self.gauges.get() else {
            return;
        };
        let glance = gauges.glance();
        let ticks = glance.ticks.ok();
        let mut past = self.past();
        let processor = ticks.and_then(|ticks| spent(past.sampled, ticks));
        past.sampled = ticks;
        past.points.push_back(Point {
            at: now(),
            memory: glance.memory.ok().and_then(share),
            processor,
        });
        while past.points.len() > KEPT {
            past.points.pop_front();
        }
    }

    fn processor(&self, glance: &Glance) -> Value {
        let ticks = match &glance.ticks {
            Ok(ticks) => *ticks,
            Err(why) => return problem(why),
        };
        let mut past = self.past();
        let (before, last) = past.looked.unzip();
        let share = spent(before.or(past.sampled), ticks).or(last);
        past.looked = share.map(|share| (ticks, share));
        object(vec![
            ("share", number(share)),
            ("cores", figure(glance.cores as u64)),
        ])
    }

    pub(crate) fn central(&self) -> Vec<(&'static str, Value)> {
        let Some(gauges) = self.gauges.get() else {
            return Vec::new();
        };
        let glance = gauges.glance();
        let mut told = vec![("cores", figure(glance.cores as u64))];
        if let Some(share) = self.processor(&glance).get("share") {
            told.push(("processor", share.clone()));
        }
        if let Ok((used, total)) = glance.memory {
            told.push(("used", figure(used)));
            told.push(("memory", figure(total)));
        }
        told
    }

    fn history(&self) -> Value {
        let each = |point: &Point| {
            object(vec![
                ("at", figure(point.at)),
                ("memory", number(point.memory)),
                ("processor", number(point.processor)),
            ])
        };
        Value::Array(self.past().points.iter().map(each).collect())
    }
}

impl Board {
    pub fn gauged(&self, gauges: Arc<dyn Gauges>) {
        self.flow.tidy.gauged(Arc::clone(&gauges));
        let _ = self.usage.gauges.set(gauges);
        self.usage.sample();
    }

    pub fn worked_by(&self, workers: Arc<dyn Workers>) {
        self.flow.crew.led_by(workers);
    }

    pub(crate) fn measured(&self, person: &Person) -> Told {
        let Some(gauges) = self.usage.gauges.get() else {
            return Err(refuse(409, "this server does not measure its use"));
        };
        let glance = gauges.glance();
        let mut told = object(vec![
            ("processor", self.usage.processor(&glance)),
            ("memory", amount(glance.memory)),
            ("disk", amount(gauges.disk())),
            ("history", self.usage.history()),
        ]);
        if self.flow.lanes.full()
            && let Some(disk) = within(&mut told, "disk")
        {
            set(disk, "low", Value::Bool(true));
        }
        let found = gauges.containers();
        if let Err(why) = &found {
            set(&mut told, "containers", problem(why));
        }
        let found = found.unwrap_or_default();
        let (tasks, others) = split(&found, &self.flow.store, person);
        set(&mut told, "tasks", tasks);
        set(&mut told, "others", others);
        Ok(told)
    }
}

#[cfg(test)]
mod tests;

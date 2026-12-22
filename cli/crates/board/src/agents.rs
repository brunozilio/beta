use crate::card::{Card, item, spoken};
use crate::events::{Folded, expire, fold};
use crate::machine::now;
use crate::people::Person;
use crate::snippet::placed;
use crate::store::{private_folder, write_whole};
use crate::tally;
use crate::value::{cut, figure, list, object, said, set, string, text};
use json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const MOST: usize = 500;
const LONGEST: usize = 20_000;
const NAMED: usize = 80;
const SAVED: Duration = Duration::from_secs(5);
const GONE: &str = "gone";
const FIRST: &str = "first";
pub const RUNNING: &str = "running";
pub const STOPPED: &str = "stopped";

struct Kept {
    card: Card,
    written: Instant,
}

type Held = HashMap<(String, String), Kept>;

#[derive(Default)]
pub struct Agents {
    folder: OnceLock<PathBuf>,
    held: Mutex<Held>,
}

fn plain(thread: &str) -> bool {
    let letter = |each: u8| each.is_ascii_alphanumeric() || b"-_.:".contains(&each);
    !thread.starts_with('.') && thread.len() <= NAMED && thread.bytes().all(letter)
}

fn trimmed(card: &mut Card) {
    let gone = card.items().len().saturating_sub(MOST);
    if gone > 0 {
        card.items_with(|items| items.drain(..gone).for_each(drop));
        let first = crate::value::whole(&card.0, FIRST).unwrap_or(0) as u64;
        card.set(FIRST, figure(first + gone as u64));
    }
}

fn bounded(event: &Value) -> Value {
    let mut event = event.clone();
    let Some(Value::Object(fields)) = crate::value::within(&mut event, "input") else {
        return event;
    };
    for (_, given) in fields {
        if let Value::String(words) = given
            && words.len() > LONGEST
        {
            *words = cut(words, LONGEST);
        }
    }
    event
}

impl Agents {
    pub fn kept_in(&self, folder: PathBuf) {
        let _ = self.folder.set(folder);
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file(&self, task: &str, thread: &str) -> Option<PathBuf> {
        let folder = self.folder.get().filter(|_| plain(thread))?;
        Some(folder.join(task).join(format!("{thread}.json")))
    }

    fn save(&self, (task, thread): (&str, &str), kept: &mut Kept) {
        kept.written = Instant::now();
        let Some(file) = self.file(task, thread) else {
            return;
        };
        if file.parent().is_some_and(|at| private_folder(at).is_ok()) {
            let _ = write_whole(&file, &kept.card.0.to_json());
        }
    }

    fn found<'a>(&self, held: &'a mut Held, (task, thread): (&str, &str)) -> Option<&'a mut Kept> {
        let key = (task.to_string(), thread.to_string());
        if !held.contains_key(&key) {
            let words = fs::read_to_string(self.file(task, thread)?).ok()?;
            let mut card = Card(json::parse(&words).ok()?);
            left(&mut card);
            let written = Instant::now();
            held.insert(key.clone(), Kept { card, written });
        }
        held.get_mut(&key)
    }

    fn with<T>(&self, at: (&str, &str), work: impl FnOnce(&mut Card) -> (T, bool)) -> Option<T> {
        let mut held = self.held();
        let kept = self.found(&mut held, at)?;
        let (made, whole) = work(&mut kept.card);
        trimmed(&mut kept.card);
        if whole || kept.written.elapsed() > SAVED {
            self.save(at, kept);
        }
        Some(made)
    }

    pub fn begun(&self, task: &str, event: &Value, carried: bool) {
        let thread = text(event, "id");
        let again = |card: &mut Card| {
            card.say("state", RUNNING);
            card.set("at", figure(now()));
            if !carried {
                card.push(spoken("user", text(event, "prompt")));
            }
            ((), true)
        };
        if self.here((task, thread)) {
            self.with((task, thread), again);
            return;
        }
        let mut card = Card(object(vec![
            ("id", string(thread)),
            ("agent", string(text(event, "agent"))),
            ("label", string(text(event, "label"))),
            ("state", string(RUNNING)),
            ("at", figure(now())),
            (FIRST, figure(0)),
            ("items", Value::Array(Vec::new())),
        ]));
        card.push(spoken("user", text(event, "prompt")));
        let written = Instant::now();
        let mut kept = Kept { card, written };
        self.save((task, thread), &mut kept);
        let key = (task.to_string(), thread.to_string());
        self.held().insert(key, kept);
    }

    pub fn heard(&self, task: &str, event: &Value, root: &Path) {
        let event = &bounded(event);
        self.with((task, text(event, "thread")), |card| {
            let mut folded = Folded::default();
            card.items_with(|items| {
                if fold(items, event, &mut folded) && text(event, "type") == "tool_result" {
                    placed(items, root);
                }
            });
            tally::kept(card, event);
            ((), false)
        });
    }

    pub fn ended(&self, task: &str, event: &Value) {
        let (ok, words) = (
            event.get("ok") == Some(&Value::Bool(true)),
            said(event.get("text")),
        );
        self.with((task, text(event, "id")), |card| {
            let stopped = card.is("state", STOPPED);
            card.items_with(|items| {
                expire(items);
                let last = items.last_mut().filter(|last| text(last, "kind") == "text");
                match last {
                    Some(last) if ok => set(last, "kind", string("result")),
                    _ if stopped || words.trim().is_empty() => {}
                    _ if ok => items.push(item("result", vec![("text", string(&words))])),
                    _ => items.push(spoken("error", &words)),
                }
            });
            card.set("ended", figure(now()));
            if !stopped {
                card.say("state", if ok { "idle" } else { "failed" });
            }
            ((), true)
        });
    }

    pub fn said(&self, at: (&str, &str), person: &Person, words: &str) {
        self.with(at, |card| {
            let mut said = spoken("user", words);
            let who = vec![("id", string(&person.id)), ("name", string(&person.name))];
            set(&mut said, "by", object(who));
            card.push(said);
            ((), true)
        });
    }

    pub fn stop(&self, at: (&str, &str)) -> bool {
        let stopped = self.with(at, |card| {
            let runs = card.is("state", RUNNING);
            if runs {
                card.say("state", STOPPED);
            }
            (runs, runs)
        });
        stopped == Some(true)
    }

    pub fn here(&self, at: (&str, &str)) -> bool {
        let here = |card: &mut Card| (card.0.get(GONE) != Some(&Value::Bool(true)), false);
        self.with(at, here) == Some(true)
    }

    pub fn lost(&self, task: &str) {
        let mut held = self.held();
        for ((of, thread), kept) in held.iter_mut().filter(|((of, _), _)| of == task) {
            left(&mut kept.card);
            self.save((of, thread), kept);
        }
        held.retain(|(of, _), _| of != task);
    }

    pub fn read(&self, at: (&str, &str), from: u64) -> Option<Value> {
        let mut held = self.held();
        let card = &self.found(&mut held, at)?.card;
        let first = crate::value::whole(&card.0, FIRST).unwrap_or(0).max(0) as u64;
        let items = list(&card.0, "items");
        let end = first + items.len() as u64;
        let from = from.clamp(first, end);
        let rest = items.get((from - first) as usize..).unwrap_or_default();
        let mut fields: Vec<(&str, Value)> = ["id", "agent", "label", "state", "at", "ended", GONE]
            .into_iter()
            .filter_map(|name| Some((name, card.0.get(name)?.clone())))
            .collect();
        fields.extend([
            (FIRST, figure(first)),
            ("from", figure(from)),
            ("items", Value::Array(rest.to_vec())),
        ]);
        Some(object(fields))
    }

    pub fn forget(&self, task: &str) {
        self.held().retain(|(of, _), _| of != task);
        if let Some(folder) = self.folder.get() {
            let _ = fs::remove_dir_all(folder.join(task));
        }
    }
}

fn left(card: &mut Card) {
    card.set(GONE, Value::Bool(true));
    card.items_with(|items| expire(items));
    if card.is("state", RUNNING) {
        card.say("state", STOPPED);
        card.set("ended", figure(now()));
    }
}

mod calls;

pub use calls::{CARRIED, again, of};

#[cfg(test)]
mod tests;

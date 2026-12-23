use crate::card::Card;
use crate::machine::now;
use crate::marking::Marks;
use crate::value::{figure, object, string};
use crate::waking::woken;
use json::Value;
use std::collections::HashMap;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const SAVED: Duration = Duration::from_millis(150);
const SHOWN: Duration = Duration::from_millis(80);

#[derive(Clone, Default)]
pub struct Listeners(Arc<Mutex<Vec<Sender<Arc<Value>>>>>);

impl Listeners {
    pub fn listen(&self) -> Receiver<Arc<Value>> {
        let (sender, receiver) = channel();
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(sender);
        receiver
    }

    pub fn close(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    pub fn tell(&self, event: Value) {
        let event = Arc::new(event);
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|each| each.send(Arc::clone(&event)).is_ok());
    }
}

pub type Wrapped = (&'static str, Option<String>);

#[derive(Default)]
struct Held {
    cards: Vec<Card>,
    shown: HashMap<String, Instant>,
    saved: Option<Instant>,
    ended: bool,
    marks: Marks,
}

struct Shelf {
    file: PathBuf,
    wrapped: Option<Wrapped>,
    listeners: Listeners,
    held: Mutex<Held>,
    woken: Condvar,
    writing: Mutex<()>,
}

#[derive(Clone)]
pub struct Store(Arc<Shelf>);

pub fn private_folder(folder: &Path) -> Result<(), String> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))
}

pub fn write_whole(file: &Path, text: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot write {}: {error}", file.display());
    let mut named = file.as_os_str().to_os_string();
    named.push(".new");
    let draft = PathBuf::from(named);
    let mut opened = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&draft)
        .map_err(failed)?;
    opened.write_all(text.as_bytes()).map_err(failed)?;
    fs::rename(&draft, file).map_err(failed)
}

fn read(file: &Path) -> Result<Vec<Card>, String> {
    if !file.exists() {
        return Ok(Vec::new());
    }
    let unread = |why: String| {
        format!(
            "cannot read {}: {why}; fix or move that file",
            file.display()
        )
    };
    let text = fs::read_to_string(file).map_err(|error| unread(error.to_string()))?;
    let Value::Array(cards) = json::parse(&text).map_err(unread)? else {
        return Err(unread("it is not a list".to_string()));
    };
    Ok(cards.into_iter().map(Card).map(woken).collect())
}

fn sorted(cards: &[Card]) -> Vec<Card> {
    let mut all = cards.to_vec();
    all.sort_by(|a, b| b.updated().total_cmp(&a.updated()));
    all
}

impl Shelf {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn event(&self, card: &Card) -> Value {
        match &self.wrapped {
            Some((name, None)) => object(vec![(name, card.0.clone())]),
            Some((name, Some(only))) => {
                object(vec![("only", string(only)), (name, card.0.clone())])
            }
            None => card.0.clone(),
        }
    }

    fn publish(&self, held: &mut Held, (id, touched): (&str, bool)) {
        let Held { cards, marks, .. } = held;
        let Some(card) = cards.iter_mut().find(|card| card.id() == id) else {
            return;
        };
        if self.wrapped.is_none() {
            marks.keep(card);
        }
        if touched {
            card.set("updatedAt", figure(now()));
        }
        self.listeners.tell(self.event(card));
        held.saved.get_or_insert_with(|| Instant::now() + SAVED);
        self.woken.notify_all();
    }

    fn write(&self) {
        let _alone = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let cards = {
            let mut held = self.held();
            held.saved = None;
            sorted(&held.cards)
        };
        let cards = cards.into_iter().map(|card| card.0).collect();
        let _ = write_whole(&self.file, &Value::Array(cards).to_json());
    }

    fn turn(&self) -> bool {
        let mut held = self.held();
        let at = Instant::now();
        let due = held.shown.iter().filter(|(_, due)| **due <= at);
        let ready: Vec<String> = due.map(|(id, _)| id.clone()).collect();
        for id in ready {
            held.shown.remove(&id);
            self.publish(&mut held, (&id, true));
        }
        if held.ended {
            drop(held);
            self.write();
            return false;
        }
        if held.saved.is_some_and(|due| due <= at) {
            drop(held);
            self.write();
            return true;
        }
        let next = held.shown.values().chain(held.saved.iter()).min().copied();
        let wait = next.map(|due| due.saturating_duration_since(at));
        let wait = wait.unwrap_or(Duration::from_secs(60));
        let _ = self.woken.wait_timeout(held, wait);
        true
    }
}

pub type Writer = thread::JoinHandle<()>;

impl Store {
    pub fn open(
        folder: &Path,
        wrapped: Option<Wrapped>,
        listeners: Listeners,
    ) -> Result<(Store, Writer), String> {
        private_folder(folder)?;
        let file = folder.join("cards.json");
        let cards = read(&file)?;
        let mut marks = Marks::new(folder);
        cards.iter().for_each(|card| marks.keep(card));
        let held = Held {
            cards,
            marks,
            ..Held::default()
        };
        let shelf = Arc::new(Shelf {
            file,
            wrapped,
            listeners,
            held: Mutex::new(held),
            woken: Condvar::new(),
            writing: Mutex::new(()),
        });
        let turning = Arc::clone(&shelf);
        let writer = thread::spawn(move || while turning.turn() {});
        Ok((Store(shelf), writer))
    }

    pub fn close(&self) {
        self.0.held().ended = true;
        self.0.woken.notify_all();
    }

    pub fn save(&self) {
        self.0.write();
    }

    pub fn all(&self) -> Vec<Card> {
        sorted(&self.0.held().cards)
    }

    pub fn get(&self, id: &str) -> Option<Card> {
        let held = self.0.held();
        held.cards.iter().find(|card| card.id() == id).cloned()
    }

    pub fn look<T>(&self, work: impl FnOnce(&[Card]) -> T) -> T {
        work(&self.0.held().cards)
    }

    pub fn tell(&self, event: Value) {
        self.0.listeners.tell(event);
    }

    pub fn edit<T>(&self, id: &str, work: impl FnOnce(&mut Card) -> T) -> Option<T> {
        let mut held = self.0.held();
        held.cards.iter_mut().find(|card| card.id() == id).map(work)
    }

    pub fn change<T>(&self, id: &str, work: impl FnOnce(&mut Card) -> T) -> Option<T> {
        self.changed((id, true), work)
    }

    pub fn changed<T>(
        &self,
        (id, touched): (&str, bool),
        work: impl FnOnce(&mut Card) -> T,
    ) -> Option<T> {
        let mut held = self.0.held();
        let found = held.cards.iter_mut().find(|card| card.id() == id);
        let done = found.map(work)?;
        self.0.publish(&mut held, (id, touched));
        Some(done)
    }

    pub fn put(&self, id: &str) {
        self.change(id, |_| ());
    }

    pub fn later(&self, id: &str) {
        let mut held = self.0.held();
        let due = Instant::now() + SHOWN;
        held.shown.entry(id.to_string()).or_insert(due);
        self.0.woken.notify_all();
    }

    pub fn add(&self, card: Card, touched: bool) -> Card {
        let id = card.id().to_string();
        let mut held = self.0.held();
        held.cards.retain(|each| each.id() != id);
        held.cards.push(card.clone());
        self.0.publish(&mut held, (&id, touched));
        let found = held.cards.iter().find(|each| each.id() == id).cloned();
        found.unwrap_or(card)
    }

    pub fn remove(&self, id: &str) {
        let mut held = self.0.held();
        let Held { cards, marks, .. } = &mut *held;
        if let Some(card) = cards.iter().find(|card| card.id() == id) {
            marks.drop(card);
        }
        cards.retain(|each| each.id() != id);
        held.shown.remove(id);
        held.saved.get_or_insert_with(|| Instant::now() + SAVED);
        let gone = vec![("id", string(id)), ("gone", Value::Bool(true))];
        self.0.listeners.tell(object(gone));
        self.0.woken.notify_all();
    }
}

#[cfg(test)]
mod tests;

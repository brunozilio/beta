use crate::card::{Card, spoken};
use crate::machine::Programs;
use crate::runner::{Heed, Runner, Turn};
use crate::store::{Listeners, Store, Writer};
use crate::value::{object, string, text};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const ID: &str = "00000000-0000-4000-8000-000000000000";
const KEPT: usize = 400;

struct Offers {
    menu: Value,
    mentions: Value,
}

pub struct Console {
    pub runner: Arc<Runner>,
    store: Store,
    workspace: PathBuf,
    listeners: Listeners,
    offers: Mutex<Offers>,
}

fn part(event: &Value, name: &str, otherwise: Value) -> Value {
    let fits =
        |found: &&Value| std::mem::discriminant(*found) == std::mem::discriminant(&otherwise);
    let found = event.get(name).filter(fits).cloned();
    found.unwrap_or(otherwise)
}

fn none() -> Value {
    Value::Array(Vec::new())
}

impl Console {
    pub fn open(
        (data, workspace, program): (&Path, &Path, &Path),
        programs: Programs,
        listeners: Listeners,
    ) -> Result<(Arc<Console>, Writer), String> {
        let folder = data.join("console");
        let (store, writer) = Store::open(&folder, Some("console"), listeners.clone())?;
        let offers = Offers {
            menu: object(vec![("entries", none()), ("arguments", object(Vec::new()))]),
            mentions: object(vec![("agents", none()), ("skills", none())]),
        };
        let console = Arc::new(Console {
            runner: Runner::new(store.clone(), program, programs),
            store,
            workspace: workspace.to_path_buf(),
            listeners,
            offers: Mutex::new(offers),
        });
        let heed: Arc<dyn Heed> = console.clone();
        console.runner.heeded_by(Arc::downgrade(&heed));
        Ok((console, writer))
    }

    fn offers(&self) -> MutexGuard<'_, Offers> {
        self.offers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn menu(&self) -> Value {
        self.offers().menu.clone()
    }

    pub fn mentions(&self) -> Value {
        self.offers().mentions.clone()
    }

    pub fn learn(&self, event: &Value) -> Option<Value> {
        let mut offers = self.offers();
        match text(event, "type") {
            "menu" => {
                offers.menu = object(vec![
                    ("entries", part(event, "entries", none())),
                    ("arguments", part(event, "arguments", object(Vec::new()))),
                ]);
                Some(object(vec![("menu", offers.menu.clone())]))
            }
            "mentions" => {
                offers.mentions = object(vec![
                    ("agents", part(event, "agents", none())),
                    ("skills", part(event, "skills", none())),
                ]);
                Some(object(vec![("mentions", offers.mentions.clone())]))
            }
            _ => None,
        }
    }

    pub fn card(&self, effort: &str) -> Card {
        let folder = self.workspace.to_string_lossy().into_owned();
        self.store.edit(ID, |card| card.say("worktree", &folder));
        if let Some(card) = self.store.get(ID) {
            return card;
        }
        let fields = vec![
            ("title", string("Console")),
            ("mode", string("default")),
            ("effort", string(effort)),
            ("worktree", string(folder)),
        ];
        self.store.add(Card::blank(ID, fields), true)
    }

    fn turn(&self, card: &Card, prompt: &str) -> Turn {
        Turn {
            prompt: prompt.to_string(),
            mode: "default".to_string(),
            effort: card.text("effort").to_string(),
            model: String::new(),
        }
    }

    pub fn start(&self, effort: &str) -> Result<(), String> {
        let card = self.card(effort);
        self.store.edit(ID, |card| card.say("session", ""));
        self.runner.open(ID, &self.turn(&card, ""))
    }

    pub fn starting(&self) -> bool {
        self.runner.running(ID) && !self.runner.alive(ID)
    }

    pub fn run(&self, effort: &str, words: &str) -> Result<(), String> {
        let card = self.card(effort);
        self.store.change(ID, |card| {
            card.push(spoken("user", words));
            card.items_with(|items| {
                let extra = items.len().saturating_sub(KEPT);
                items.drain(..extra);
            });
        });
        self.runner.send(ID, &self.turn(&card, words))
    }

    pub fn reply(&self, asked: i64, given: (Option<&Value>, bool)) -> bool {
        self.runner.dialog(ID, asked, given)
    }

    pub fn interrupt(&self) -> bool {
        self.runner.interrupt(ID)
    }

    pub fn forget(&self) {
        self.store.change(ID, |card| card.items_with(Vec::clear));
    }

    pub fn close(&self) {
        self.runner.stop();
        self.store.close();
    }
}

impl Heed for Console {
    fn offered(&self, event: &Value) {
        if let Some(told) = self.learn(event) {
            self.listeners.tell(told);
        }
    }
}

#[cfg(test)]
mod tests;

use crate::card::{Card, spoken};
use crate::machine::Programs;
use crate::runner::{Heed, Runner, Turn};
use crate::store::{Listeners, Store, Wrapped, Writer};
use crate::value::{list, object, set, string, text};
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

pub struct Place<'a> {
    pub folder: &'a Path,
    pub workspace: &'a Path,
    pub program: &'a Path,
    pub wrapped: Wrapped,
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

fn models(arguments: &Value) -> Vec<Value> {
    list(arguments, "model").to_vec()
}

pub fn described(pairs: Vec<(String, String)>) -> Value {
    let mut kept: Vec<(String, Value)> = Vec::new();
    for (id, about) in pairs {
        if !kept.iter().any(|(known, _)| *known == id) {
            kept.push((id, string(about)));
        }
    }
    Value::Object(kept)
}

impl Console {
    pub fn open(
        place: &Place,
        programs: Programs,
        listeners: Listeners,
    ) -> Result<(Arc<Console>, Writer), String> {
        let wrapped = Some(place.wrapped.clone());
        let (store, writer) = Store::open(place.folder, wrapped, listeners.clone())?;
        let offers = Offers {
            menu: object(vec![("entries", none()), ("arguments", object(Vec::new()))]),
            mentions: object(vec![("agents", none()), ("skills", none())]),
        };
        let console = Arc::new(Console {
            runner: Runner::new(store.clone(), place.program, programs),
            store,
            workspace: place.workspace.to_path_buf(),
            listeners,
            offers: Mutex::new(offers),
        });
        if place.wrapped.1.is_none() {
            let heed: Arc<dyn Heed> = console.clone();
            console.runner.heeded_by(Arc::downgrade(&heed));
        }
        Ok((console, writer))
    }

    fn offers(&self) -> MutexGuard<'_, Offers> {
        self.offers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn menu(&self) -> Value {
        self.offers().menu.clone()
    }

    fn listed(&self) -> Vec<Value> {
        let offers = self.offers();
        let listed = offers.menu.get("arguments").map(models);
        listed.unwrap_or_default()
    }

    pub fn models(&self) -> Vec<String> {
        let listed = self.listed();
        let ids = listed.iter().map(|each| text(each, "name").to_string());
        ids.collect()
    }

    pub fn described(&self) -> Vec<(String, String)> {
        let listed = self.listed();
        let pair = |each: &Value| {
            (
                text(each, "name").to_string(),
                text(each, "description").to_string(),
            )
        };
        let pairs = listed.iter().map(pair);
        pairs
            .filter(|(id, about)| !id.is_empty() && !about.is_empty())
            .collect()
    }

    pub fn mentions(&self) -> Value {
        self.offers().mentions.clone()
    }

    pub fn learn(&self, event: &Value) -> Option<Value> {
        let mut offers = self.offers();
        match text(event, "type") {
            "menu" => {
                let mut arguments = part(event, "arguments", object(Vec::new()));
                let known = offers.menu.get("arguments").map(models);
                if let Some(known) =
                    known.filter(|known| !known.is_empty() && models(&arguments).is_empty())
                {
                    set(&mut arguments, "model", Value::Array(known));
                }
                offers.menu = object(vec![
                    ("entries", part(event, "entries", none())),
                    ("arguments", arguments),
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

    fn turn(&self, prompt: &str) -> Turn {
        Turn {
            prompt: prompt.to_string(),
            mode: "default".to_string(),
            effort: String::new(),
            model: String::new(),
            images: Vec::new(),
        }
    }

    pub fn start(&self, effort: &str) -> Result<(), String> {
        self.card(effort);
        self.store.edit(ID, |card| card.say("session", ""));
        self.runner.open(ID, &self.turn(""))
    }

    pub fn alive(&self) -> bool {
        self.runner.alive(ID)
    }

    pub fn starting(&self) -> bool {
        self.runner.running(ID) && !self.runner.alive(ID)
    }

    pub fn run(&self, effort: &str, words: &str) -> Result<(), String> {
        self.card(effort);
        self.store.change(ID, |card| {
            card.push(spoken("user", words));
            card.items_with(|items| {
                let extra = items.len().saturating_sub(KEPT);
                items.drain(..extra);
            });
        });
        self.runner.send(ID, &self.turn(words))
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

    fn chose(&self, _id: &str, (model, effort): (&str, &str)) -> bool {
        self.store.edit(ID, |card| card.say("effort", effort));
        let chosen = vec![("model", string(model)), ("effort", string(effort))];
        self.listeners
            .tell(object(vec![("chosen", object(chosen))]));
        false
    }
}

#[cfg(test)]
mod tests;

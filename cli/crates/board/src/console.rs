use crate::card::{Card, spoken};
use crate::machine::Programs;
use crate::runner::{Ended, Heed, Runner, Turn};
use crate::store::{Listeners, Store, Wrapped, Writer};
use crate::value::{list, object, set, string, text, within};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

pub const ID: &str = "00000000-0000-4000-8000-000000000000";
const KEPT: usize = 400;
const PROVIDER: &str = "/provider";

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
    after: OnceLock<Box<dyn Fn() + Send + Sync>>,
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

const RETIRED: &str = "local:";
const ROUTED: &str = ":auto";

pub fn offered(model: &str) -> bool {
    !model.starts_with(RETIRED) && !model.ends_with(ROUTED)
}

fn offered_only(arguments: &mut Value) {
    if arguments.get("model").is_none() {
        return;
    }
    let kept = models(arguments).into_iter();
    let kept = kept.filter(|each| offered(text(each, "name")));
    set(arguments, "model", Value::Array(kept.collect()));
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
            after: OnceLock::new(),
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

    pub fn models(&self) -> Vec<String> {
        let offers = self.offers();
        let listed = offers.menu.get("arguments").map(models);
        let listed = listed.unwrap_or_default();
        let ids = listed.iter().map(|each| text(each, "name").to_string());
        ids.collect()
    }

    pub fn mentions(&self) -> Value {
        self.offers().mentions.clone()
    }

    pub fn learn(&self, event: &Value) -> Option<Value> {
        let mut offers = self.offers();
        match text(event, "type") {
            "menu" => {
                let mut arguments = part(event, "arguments", object(Vec::new()));
                offered_only(&mut arguments);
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

    pub fn left(&self, line: &str) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let [PROVIDER, gone, "off"] = words[..] else {
            return;
        };
        let lead = format!("{gone}:");
        let mut offers = self.offers();
        if let Some(arguments) = within(&mut offers.menu, "arguments") {
            let kept = models(arguments).into_iter();
            let kept = kept.filter(|each| !text(each, "name").starts_with(&lead));
            set(arguments, "model", Value::Array(kept.collect()));
        }
    }

    pub fn after_accounts(&self, work: impl Fn() + Send + Sync + 'static) {
        let _ = self.after.set(Box::new(work));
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
            tiers: Vec::new(),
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
    fn turned(&self, _id: &str, ended: &Ended) {
        self.left(&ended.line);
        if ended.line.starts_with(PROVIDER)
            && let Some(after) = self.after.get()
        {
            after();
        }
    }

    fn offered(&self, event: &Value) {
        if let Some(told) = self.learn(event) {
            self.listeners.tell(told);
        }
    }

    fn chose(&self, _id: &str, (_, effort): (&str, &str)) -> Option<Vec<String>> {
        self.store.edit(ID, |card| card.say("effort", effort));
        None
    }
}

#[cfg(test)]
mod tests;

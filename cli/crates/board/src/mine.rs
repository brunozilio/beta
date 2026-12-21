use crate::accounts::Accounts;
use crate::console::{Console, Place, described};
use crate::flow::Flow;
use crate::owners::Owner;
use crate::runner::{Ended, Heed};
use crate::store::{Listeners, Writer, private_folder};
use crate::value::{object, string, text};
use json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

pub const NAME: &str = "mine";

struct One {
    console: Arc<Console>,
    _heed: Arc<dyn Heed>,
}

#[derive(Default)]
struct Held {
    all: HashMap<String, One>,
    writers: Vec<Writer>,
}

pub struct Mine {
    flow: Arc<Flow>,
    accounts: Arc<Accounts>,
    listeners: Listeners,
    held: Mutex<Held>,
}

struct Own {
    owner: Owner,
    flow: Arc<Flow>,
    accounts: Arc<Accounts>,
    listeners: Listeners,
    console: Weak<Console>,
}

impl Own {
    fn tell(&self, name: &str, value: Value) {
        let only = ("only", string(&self.owner.id));
        self.listeners.tell(object(vec![only, (name, value)]));
    }
}

impl Heed for Own {
    fn person(&self, _id: &str) -> Result<Option<String>, String> {
        self.flow.lent(&self.owner)
    }

    fn turned(&self, _id: &str, _ended: &Ended) {
        self.accounts.forget(&self.owner.id);
        self.flow.renewed(Some(&self.owner.id));
        self.tell("accounts", Value::Bool(true));
    }

    fn offered(&self, event: &Value) {
        let Some(console) = self.console.upgrade() else {
            return;
        };
        if text(event, "type") == "menu" && console.learn(event).is_some() {
            let models = console.models().iter().map(string).collect();
            let only = ("only", string(&self.owner.id));
            let about = ("described", described(console.described()));
            let models = ("models", Value::Array(models));
            self.listeners.tell(object(vec![only, models, about]));
        }
    }

    fn chose(&self, _id: &str, (model, effort): (&str, &str)) -> bool {
        let chosen = vec![("model", string(model)), ("effort", string(effort))];
        self.tell("chosen", object(chosen));
        false
    }
}

impl Mine {
    pub fn new(flow: Arc<Flow>, accounts: Arc<Accounts>, listeners: Listeners) -> Mine {
        Mine {
            flow,
            accounts,
            listeners,
            held: Mutex::default(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn of(&self, owner: &Owner) -> Result<Arc<Console>, String> {
        let mut held = self.held();
        if let Some(one) = held.all.get(&owner.id) {
            return Ok(Arc::clone(&one.console));
        }
        let folder = owner.folder(&self.flow.delivery.home);
        let room = folder.join("room");
        private_folder(&room)?;
        let place = Place {
            folder: &folder.join("console"),
            workspace: &room,
            program: self.flow.runner.program(),
            wrapped: (NAME, Some(owner.id.clone())),
        };
        let (console, writer) =
            Console::open(&place, self.flow.programs.clone(), self.listeners.clone())?;
        let heed: Arc<dyn Heed> = Arc::new(Own {
            owner: owner.clone(),
            flow: Arc::clone(&self.flow),
            accounts: Arc::clone(&self.accounts),
            listeners: self.listeners.clone(),
            console: Arc::downgrade(&console),
        });
        console.runner.heeded_by(Arc::downgrade(&heed));
        held.writers.push(writer);
        let one = One {
            console: Arc::clone(&console),
            _heed: heed,
        };
        held.all.insert(owner.id.clone(), one);
        Ok(console)
    }

    pub fn opened(&self, owner: &Owner) -> Result<Arc<Console>, String> {
        let console = self.of(owner)?;
        if !console.alive() {
            console.start("medium")?;
        }
        Ok(console)
    }

    fn own(&self, owner: &Owner) -> Option<Arc<Console>> {
        let home = &self.flow.delivery.home;
        if owner.runs_it || !owner.folder(home).join("config.json").exists() {
            return None;
        }
        self.opened(owner).ok()
    }

    pub fn models(&self, owner: &Owner) -> Vec<String> {
        self.own(owner)
            .map_or(Vec::new(), |console| console.models())
    }

    pub fn described(&self, owner: &Owner) -> Vec<(String, String)> {
        self.own(owner)
            .map_or(Vec::new(), |console| console.described())
    }

    pub fn rest(&self) {
        for one in self.held().all.values() {
            one.console.runner.rest();
        }
    }

    pub fn renewed(&self) {
        for one in self.held().all.values() {
            one.console.runner.renewed(|_| true);
        }
    }

    pub fn close(&self) {
        let (all, writers) = {
            let mut held = self.held();
            (
                std::mem::take(&mut held.all),
                std::mem::take(&mut held.writers),
            )
        };
        for one in all.values() {
            one.console.close();
        }
        for writer in writers {
            let _ = writer.join();
        }
    }
}

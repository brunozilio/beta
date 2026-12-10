use json::Value;
use sdk::Message;
use sdk::ports::{Store, Vault};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Shelf {
    config: Mutex<Option<Value>>,
    conversations: Mutex<BTreeMap<String, Vec<Message>>>,
    titles: Mutex<BTreeMap<String, String>>,
    spent: Mutex<BTreeMap<String, Vec<Value>>>,
    secrets: Mutex<BTreeMap<String, Value>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    pub fn configure(&self, text: &str) {
        *held(&self.config) = json::parse(text).ok();
    }

    pub fn saved(&self) -> String {
        held(&self.config)
            .as_ref()
            .map(Value::to_json)
            .unwrap_or_default()
    }
}

impl Store for Shelf {
    fn config(&self) -> Result<Option<Value>, String> {
        Ok(held(&self.config).clone())
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        *held(&self.config) = Some(config.clone());
        Ok(())
    }

    fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        let mut all = held(&self.conversations);
        all.entry(id.to_string())
            .or_default()
            .extend_from_slice(messages);
        Ok(())
    }

    fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        let mut all = held(&self.conversations);
        if messages.is_empty() {
            all.remove(id);
        } else {
            all.insert(id.to_string(), messages.to_vec());
        }
        Ok(())
    }

    fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        let found = held(&self.conversations).get(id).cloned();
        found.ok_or_else(|| format!("there is no conversation {id}"))
    }

    fn name(&self, id: &str, title: &str) -> Result<(), String> {
        held(&self.titles).insert(id.to_string(), title.to_string());
        Ok(())
    }

    fn title(&self, id: &str) -> Option<String> {
        held(&self.titles).get(id).cloned()
    }

    fn conversations(&self) -> Vec<String> {
        held(&self.conversations).keys().cloned().collect()
    }

    fn spend(&self, id: &str, call: &Value) -> Result<(), String> {
        let mut all = held(&self.spent);
        all.entry(id.to_string()).or_default().push(call.clone());
        Ok(())
    }

    fn spending(&self, id: &str) -> Vec<Value> {
        held(&self.spent).get(id).cloned().unwrap_or_default()
    }

    fn location(&self) -> String {
        "memory".to_string()
    }
}

impl Vault for Shelf {
    fn get(&self, name: &str) -> Result<Option<Value>, String> {
        Ok(held(&self.secrets).get(name).cloned())
    }

    fn put(&self, name: &str, value: Option<&Value>) -> Result<(), String> {
        let mut all = held(&self.secrets);
        match value {
            Some(value) => all.insert(name.to_string(), value.clone()),
            None => all.remove(name),
        };
        Ok(())
    }
}

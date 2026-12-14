use json::Value;
use sdk::ports::{Store, Vault};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Shelf {
    config: Mutex<Option<Value>>,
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

use json::Value;
use sdk::ports::Vault;
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Shelf {
    secrets: Mutex<BTreeMap<String, Value>>,
}

fn held<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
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

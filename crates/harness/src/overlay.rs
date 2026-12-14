use json::Value;
use sdk::ports::Store;

pub struct Overlaid<'a> {
    pub store: &'a dyn Store,
    pub given: Vec<(String, Value)>,
}

fn fields(value: Option<Value>) -> Vec<(String, Value)> {
    match value {
        Some(Value::Object(fields)) => fields,
        _ => Vec::new(),
    }
}

impl Store for Overlaid<'_> {
    fn config(&self) -> Result<Option<Value>, String> {
        let found = self.store.config()?;
        if self.given.is_empty() {
            return Ok(found);
        }
        let mut all = fields(found);
        for (key, value) in &self.given {
            all.retain(|(name, _)| name != key);
            all.push((key.clone(), value.clone()));
        }
        Ok(Some(Value::Object(all)))
    }

    fn save_config(&self, config: &Value) -> Result<(), String> {
        if self.given.is_empty() {
            return self.store.save_config(config);
        }
        let kept = fields(self.store.config()?);
        let given = |key: &str| self.given.iter().any(|(name, _)| name == key);
        let mut all = fields(Some(config.clone()));
        all.retain(|(key, _)| !given(key));
        all.extend(kept.into_iter().filter(|(key, _)| given(key)));
        self.store.save_config(&Value::Object(all))
    }

    fn spend(&self, id: &str, call: &Value) -> Result<(), String> {
        self.store.spend(id, call)
    }

    fn spending(&self, id: &str) -> Vec<Value> {
        self.store.spending(id)
    }

    fn location(&self) -> String {
        self.store.location()
    }
}

#[cfg(test)]
mod tests;

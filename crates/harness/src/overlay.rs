use json::Value;
use sdk::Message;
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

    fn append(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.append(id, messages)
    }

    fn rewrite(&self, id: &str, messages: &[Message]) -> Result<(), String> {
        self.store.rewrite(id, messages)
    }

    fn load(&self, id: &str) -> Result<Vec<Message>, String> {
        self.store.load(id)
    }

    fn name(&self, id: &str, title: &str) -> Result<(), String> {
        self.store.name(id, title)
    }

    fn title(&self, id: &str) -> Option<String> {
        self.store.title(id)
    }

    fn conversations(&self) -> Vec<String> {
        self.store.conversations()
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
mod tests {
    use super::Overlaid;
    use json::Value;
    use sdk::ports::Store;
    use testkit::Shelf;

    fn given(pairs: &[(&str, &str)]) -> Vec<(String, Value)> {
        let parsed = pairs
            .iter()
            .map(|(key, value)| (key.to_string(), json::parse(value).unwrap()));
        parsed.collect()
    }

    #[test]
    fn the_given_values_are_read_over_the_file_and_never_written_to_it() {
        let shelf = Shelf::default();
        shelf.configure(r#"{"model":"lines:m1","advisor":true}"#);
        let store = Overlaid {
            store: &shelf,
            given: given(&[("advisor", "false"), ("reminders", r#"{"verify":false}"#)]),
        };
        let read = store.config().unwrap().unwrap();
        assert_eq!(read.get("advisor"), Some(&Value::Bool(false)));
        assert_eq!(read.get("model").and_then(Value::as_str), Some("lines:m1"));
        let mut changed = read.as_object().unwrap().to_vec();
        changed.retain(|(key, _)| key != "model");
        changed.push(("model".to_string(), Value::String("lines:m2".to_string())));
        store.save_config(&Value::Object(changed)).unwrap();
        let written = shelf.config().unwrap().unwrap();
        assert_eq!(written.get("advisor"), Some(&Value::Bool(true)));
        assert_eq!(written.get("reminders"), None);
        assert_eq!(
            written.get("model").and_then(Value::as_str),
            Some("lines:m2")
        );
    }

    #[test]
    fn with_nothing_given_the_store_is_read_and_written_as_it_is() {
        let shelf = Shelf::default();
        let store = Overlaid {
            store: &shelf,
            given: Vec::new(),
        };
        assert_eq!(store.config(), Ok(None));
        store
            .save_config(&json::parse(r#"{"suggest":true}"#).unwrap())
            .unwrap();
        assert!(shelf.saved().contains(r#""suggest":true"#));
    }
}

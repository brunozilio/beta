use crate::codec::{object, string, text};
use json::Value;

pub const KEYS: [&str; 3] = ["model", "effort", "style"];

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Saved {
    pub model: String,
    pub effort: String,
    pub style: String,
    sections: Vec<(String, Value)>,
    pinned: Option<(String, String)>,
}

fn sections(value: &Value) -> Vec<(String, Value)> {
    let all = value.as_object().unwrap_or_default().iter();
    all.filter(|(key, _)| !KEYS.contains(&key.as_str()))
        .cloned()
        .collect()
}

impl Saved {
    pub fn load(config: Option<&Value>) -> Saved {
        let Some(value) = config else {
            return Saved::default();
        };
        Saved {
            model: text(value, "model").to_string(),
            effort: text(value, "effort").to_string(),
            style: text(value, "style").to_string(),
            sections: sections(value),
            pinned: None,
        }
    }

    pub fn pin(&mut self, model: &str, effort: &str) {
        if self.pinned.is_none() {
            self.pinned = Some((self.model.clone(), self.effort.clone()));
        }
        self.model = model.to_string();
        self.effort = effort.to_string();
    }

    pub fn value(&self) -> Value {
        let (model, effort) = match &self.pinned {
            Some((model, effort)) => (model, effort),
            None => (&self.model, &self.effort),
        };
        let mut fields = vec![
            ("model", string(model)),
            ("effort", string(effort)),
            ("style", string(&self.style)),
        ];
        let sections = self.sections.iter();
        fields.extend(sections.map(|(key, value)| (key.as_str(), value.clone())));
        object(fields)
    }

    pub fn section(&self, key: &str) -> Option<&Value> {
        let found = self.sections.iter().find(|(name, _)| name == key);
        found.map(|(_, value)| value)
    }

    pub fn set_section(&mut self, key: &str, value: Option<Value>) -> Result<(), String> {
        if KEYS.contains(&key) {
            return Err(format!(
                "{key} is kept by its own setting in config.json; change it with its command"
            ));
        }
        self.sections.retain(|(name, _)| name != key);
        self.sections
            .extend(value.map(|value| (key.to_string(), value)));
        Ok(())
    }
}

#[cfg(test)]
mod tests;

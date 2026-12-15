use crate::fields::{Fields, object, strings};
use json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Diff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

impl Diff {
    pub fn between(before: &Value, after: &Value) -> Diff {
        let mut diff = Diff::default();
        diff.walk("", before, after);
        diff
    }

    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }

    fn walk(&mut self, at: &str, before: &Value, after: &Value) {
        match (before, after) {
            (Value::Object(old), Value::Object(new)) => {
                for (key, value) in old {
                    match new.iter().find(|(name, _)| name == key) {
                        Some((_, other)) => self.walk(&joined(at, key), value, other),
                        None => self.removed.push(joined(at, key)),
                    }
                }
                let fresh = new
                    .iter()
                    .filter(|(key, _)| !old.iter().any(|(k, _)| k == key));
                self.added.extend(fresh.map(|(key, _)| joined(at, key)));
            }
            (Value::Array(old), Value::Array(new)) => {
                for (index, value) in old.iter().enumerate() {
                    let path = joined(at, &index.to_string());
                    match new.get(index) {
                        Some(other) => self.walk(&path, value, other),
                        None => self.removed.push(path),
                    }
                }
                let fresh = (old.len()..new.len()).map(|index| joined(at, &index.to_string()));
                self.added.extend(fresh);
            }
            _ if before != after => self.changed.push(at.to_string()),
            _ => {}
        }
    }

    pub fn to_json(&self) -> Value {
        object(vec![
            ("added", strings(&self.added)),
            ("removed", strings(&self.removed)),
            ("changed", strings(&self.changed)),
        ])
    }

    pub fn from_json(value: &Value) -> Result<Diff, String> {
        let fields = Fields::of(value, "diff", &["added", "removed", "changed"])?;
        let paths = |key: &str| match fields.optional(key) {
            Some(_) => fields.names(key),
            None => Ok(Vec::new()),
        };
        Ok(Diff {
            added: paths("added")?,
            removed: paths("removed")?,
            changed: paths("changed")?,
        })
    }
}

fn joined(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_string()
    } else {
        format!("{at}.{key}")
    }
}

#[cfg(test)]
mod tests;

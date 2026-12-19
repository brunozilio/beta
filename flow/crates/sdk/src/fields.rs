mod build;
mod values;

pub use build::{object, optional, signed, string, strings, unsigned};
pub use values::{count, flag, id, list, name, number, span, text, time, whole};

use json::Value;

pub const LARGEST: u64 = 9_007_199_254_740_991;
pub const NAME_LIMIT: usize = 1024;
pub const TEXT_LIMIT: usize = 1024 * 1024;
pub const LIST_LIMIT: usize = 1_000_000;

pub struct Fields<'a> {
    what: String,
    fields: &'a [(String, Value)],
}

impl<'a> Fields<'a> {
    pub fn of(value: &'a Value, what: &str, known: &[&str]) -> Result<Self, String> {
        let Some(fields) = value.as_object() else {
            return Err(format!(
                "{what} must be a JSON object; write it as {{ ... }}"
            ));
        };
        for (index, (key, _)) in fields.iter().enumerate() {
            if !known.contains(&key.as_str()) {
                return Err(format!(
                    "{what} has an unknown field \"{}\"; remove it or use one of: {}",
                    shown(key),
                    known.join(", ")
                ));
            }
            if fields[..index].iter().any(|(other, _)| other == key) {
                return Err(format!("{what} gives \"{}\" twice; keep one", shown(key)));
            }
        }
        Ok(Fields {
            what: what.to_string(),
            fields,
        })
    }

    pub fn what(&self) -> &str {
        &self.what
    }

    pub fn inner(&self, key: &str) -> String {
        format!("{}.{key}", self.what)
    }

    pub fn has(&self, key: &str) -> bool {
        self.optional(key).is_some()
    }

    pub fn raw(&self, key: &str) -> Option<&'a Value> {
        let found = self.fields.iter().find(|(name, _)| name == key);
        found.map(|(_, value)| value)
    }

    pub fn optional(&self, key: &str) -> Option<&'a Value> {
        self.raw(key).filter(|value| !matches!(value, Value::Null))
    }

    pub fn required(&self, key: &str) -> Result<&'a Value, String> {
        self.optional(key)
            .ok_or_else(|| format!("{} needs \"{key}\"; add it", self.what))
    }

    pub fn value(&self, key: &str) -> Result<Value, String> {
        let found = self.raw(key).cloned();
        found.ok_or_else(|| format!("{} needs \"{key}\"; add it, null if it is empty", self.what))
    }

    fn read<T>(
        &self,
        key: &str,
        read: impl Fn(&'a Value, &str) -> Result<T, String>,
    ) -> Result<T, String> {
        read(self.required(key)?, &self.inner(key))
    }

    fn read_or<T>(
        &self,
        key: &str,
        read: impl Fn(&'a Value, &str) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        let found = self.optional(key);
        found.map(|value| read(value, &self.inner(key))).transpose()
    }

    pub fn name(&self, key: &str) -> Result<String, String> {
        self.read(key, name)
    }

    pub fn name_or(&self, key: &str) -> Result<Option<String>, String> {
        self.read_or(key, name)
    }

    pub fn id(&self, key: &str) -> Result<String, String> {
        Ok(self.read_or(key, id)?.unwrap_or_default())
    }

    pub fn text(&self, key: &str) -> Result<String, String> {
        self.read(key, text)
    }

    pub fn text_or(&self, key: &str) -> Result<Option<String>, String> {
        self.read_or(key, text)
    }

    pub fn whole(&self, key: &str) -> Result<u64, String> {
        self.read(key, whole)
    }

    pub fn whole_or(&self, key: &str) -> Result<Option<u64>, String> {
        self.read_or(key, whole)
    }

    pub fn count(&self, key: &str) -> Result<u32, String> {
        self.read(key, count)
    }

    pub fn count_or(&self, key: &str) -> Result<Option<u32>, String> {
        self.read_or(key, count)
    }

    pub fn time(&self, key: &str) -> Result<i64, String> {
        self.read(key, time)
    }

    pub fn time_or(&self, key: &str) -> Result<Option<i64>, String> {
        self.read_or(key, time)
    }

    pub fn number_or(&self, key: &str) -> Result<Option<f64>, String> {
        self.read_or(key, number)
    }

    pub fn flag_or(&self, key: &str) -> Result<Option<bool>, String> {
        self.read_or(key, flag)
    }

    pub fn duration(&self, key: &str) -> Result<u64, String> {
        self.read(key, span)
    }

    pub fn duration_or(&self, key: &str) -> Result<Option<u64>, String> {
        self.read_or(key, span)
    }

    pub fn list(&self, key: &str) -> Result<&'a [Value], String> {
        self.read(key, list)
    }

    pub fn list_or(&self, key: &str) -> Result<&'a [Value], String> {
        Ok(self.read_or(key, list)?.unwrap_or(&[]))
    }

    pub fn names(&self, key: &str) -> Result<Vec<String>, String> {
        self.each(self.list(key)?, key, name)
    }

    pub fn names_or(&self, key: &str) -> Result<Vec<String>, String> {
        self.each(self.list_or(key)?, key, name)
    }

    pub fn texts_or(&self, key: &str) -> Result<Vec<String>, String> {
        self.each(self.list_or(key)?, key, text)
    }

    fn each(
        &self,
        items: &[Value],
        key: &str,
        read: impl Fn(&Value, &str) -> Result<String, String>,
    ) -> Result<Vec<String>, String> {
        let at =
            |(index, item): (usize, &Value)| read(item, &format!("{}[{index}]", self.inner(key)));
        items.iter().enumerate().map(at).collect()
    }

    pub fn attributes(&self, key: &str) -> Result<Vec<(String, Value)>, String> {
        let Some(value) = self.optional(key) else {
            return Ok(Vec::new());
        };
        let what = self.inner(key);
        let Some(pairs) = value.as_object() else {
            return Err(format!("{what} must be a JSON object of names and values"));
        };
        if pairs.len() > LIST_LIMIT {
            return Err(format!(
                "{what} holds more than {LIST_LIMIT} entries; send fewer"
            ));
        }
        for (index, (key, _)) in pairs.iter().enumerate() {
            name(&Value::String(key.clone()), &format!("a name in {what}"))?;
            if pairs[..index].iter().any(|(other, _)| other == key) {
                return Err(format!("{what} gives \"{}\" twice; keep one", shown(key)));
            }
        }
        Ok(pairs.to_vec())
    }
}

fn shown(key: &str) -> String {
    key.chars().take(64).filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests;

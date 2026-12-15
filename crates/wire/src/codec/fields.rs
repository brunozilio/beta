use super::{LIST_LIMIT, NAME_LIMIT, TEXT_LIMIT};
use json::Value;

pub const LARGEST: u64 = 9_007_199_254_740_991;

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
                return Err(format!("{what} gives \"{key}\" twice; keep one"));
            }
        }
        Ok(Fields {
            what: what.to_string(),
            fields,
        })
    }

    pub fn inner(&self, key: &str) -> String {
        format!("{}.{key}", self.what)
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

    pub fn name(&self, key: &str) -> Result<String, String> {
        name(self.required(key)?, &self.inner(key))
    }

    pub fn name_or(&self, key: &str) -> Result<Option<String>, String> {
        let found = self.optional(key);
        found.map(|value| name(value, &self.inner(key))).transpose()
    }

    pub fn id(&self, key: &str) -> Result<String, String> {
        match self.optional(key) {
            Some(value) => id(value, &self.inner(key)),
            None => Ok(String::new()),
        }
    }

    pub fn text(&self, key: &str) -> Result<String, String> {
        text(self.required(key)?, &self.inner(key))
    }

    pub fn text_or(&self, key: &str) -> Result<Option<String>, String> {
        let found = self.optional(key);
        found.map(|value| text(value, &self.inner(key))).transpose()
    }

    pub fn whole(&self, key: &str) -> Result<u64, String> {
        whole(self.required(key)?, &self.inner(key))
    }

    pub fn whole_or(&self, key: &str) -> Result<Option<u64>, String> {
        let found = self.optional(key);
        found
            .map(|value| whole(value, &self.inner(key)))
            .transpose()
    }

    pub fn count(&self, key: &str) -> Result<u32, String> {
        let whole = self.whole(key)?;
        let what = self.inner(key);
        u32::try_from(whole).map_err(|_| format!("{what} must be at most {}", u32::MAX))
    }

    pub fn time(&self, key: &str) -> Result<i64, String> {
        time(self.required(key)?, &self.inner(key))
    }

    pub fn time_or(&self, key: &str) -> Result<Option<i64>, String> {
        let found = self.optional(key);
        found.map(|value| time(value, &self.inner(key))).transpose()
    }

    pub fn list(&self, key: &str) -> Result<&'a [Value], String> {
        match self.optional(key) {
            Some(value) => list(value, &self.inner(key)),
            None => Ok(&[]),
        }
    }

    pub fn names(&self, key: &str) -> Result<Vec<String>, String> {
        let at =
            |(index, item): (usize, &Value)| name(item, &format!("{}[{index}]", self.inner(key)));
        self.list(key)?.iter().enumerate().map(at).collect()
    }

    pub fn texts(&self, key: &str) -> Result<Vec<String>, String> {
        let at =
            |(index, item): (usize, &Value)| text(item, &format!("{}[{index}]", self.inner(key)));
        self.list(key)?.iter().enumerate().map(at).collect()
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
                return Err(format!("{what} gives \"{key}\" twice; keep one"));
            }
        }
        Ok(pairs.to_vec())
    }
}

fn shown(key: &str) -> String {
    key.chars().take(64).filter(|c| !c.is_control()).collect()
}

pub fn list<'a>(value: &'a Value, what: &str) -> Result<&'a [Value], String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{what} must be a list; write it as [ ... ]"))?;
    if items.len() > LIST_LIMIT {
        return Err(format!(
            "{what} holds {} items, more than {LIST_LIMIT}; send fewer",
            items.len()
        ));
    }
    Ok(items)
}

pub fn text(value: &Value, what: &str) -> Result<String, String> {
    let written = value
        .as_str()
        .ok_or_else(|| format!("{what} must be a string; write it between quotes"))?;
    if written.len() > TEXT_LIMIT {
        return Err(format!(
            "{what} is {} bytes, longer than {TEXT_LIMIT}; shorten it",
            written.len()
        ));
    }
    Ok(written.to_string())
}

pub fn id(value: &Value, what: &str) -> Result<String, String> {
    let written = text(value, what)?;
    if written.len() > NAME_LIMIT {
        return Err(format!(
            "{what} is {} bytes, longer than {NAME_LIMIT}; shorten it",
            written.len()
        ));
    }
    if written.chars().any(char::is_control) {
        return Err(format!(
            "{what} holds a control character; use printable characters only"
        ));
    }
    Ok(written)
}

pub fn name(value: &Value, what: &str) -> Result<String, String> {
    let written = id(value, what)?;
    if written.trim().is_empty() {
        return Err(format!("{what} must not be empty; give it a name"));
    }
    Ok(written)
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    match value.as_f64() {
        Some(number) if number.is_finite() => Ok(number),
        _ => Err(format!("{what} must be a number")),
    }
}

pub fn whole(value: &Value, what: &str) -> Result<u64, String> {
    let number = number(value, what)?;
    if number < 0.0 || number.fract() != 0.0 || number > LARGEST as f64 {
        return Err(format!(
            "{what} must be a whole number from 0 to {LARGEST}; {number} is not"
        ));
    }
    Ok(number as u64)
}

pub fn time(value: &Value, what: &str) -> Result<i64, String> {
    let number = number(value, what)?;
    if number.fract() != 0.0 || number.abs() > LARGEST as f64 {
        return Err(format!(
            "{what} must be a time in whole milliseconds since 1970; {number} is not"
        ));
    }
    Ok(number as i64)
}

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub fn unsigned(number: u64) -> Value {
    Value::Number(number as f64)
}

pub fn signed(number: i64) -> Value {
    Value::Number(number as f64)
}

pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|item| string(item)).collect())
}

pub fn optional<T>(value: Option<T>, put: impl Fn(T) -> Value) -> Value {
    value.map_or(Value::Null, put)
}

#[cfg(test)]
mod tests;

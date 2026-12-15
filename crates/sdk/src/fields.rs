use crate::policy::duration;
use json::Value;

pub(crate) const LARGEST: u64 = 9_007_199_254_740_991;

pub(crate) struct Fields<'a> {
    what: String,
    fields: &'a [(String, Value)],
}

impl<'a> Fields<'a> {
    pub(crate) fn of(value: &'a Value, what: &str, known: &[&str]) -> Result<Self, String> {
        let Some(fields) = value.as_object() else {
            return Err(format!(
                "{what} must be a JSON object; write it as {{ ... }}"
            ));
        };
        for (index, (key, _)) in fields.iter().enumerate() {
            if !known.contains(&key.as_str()) {
                return Err(format!(
                    "{what} has an unknown field \"{key}\"; remove it or use one of: {}",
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

    pub(crate) fn what(&self) -> &str {
        &self.what
    }

    pub(crate) fn inner(&self, key: &str) -> String {
        format!("{}.{key}", self.what)
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.optional(key).is_some()
    }

    pub(crate) fn raw(&self, key: &str) -> Option<&'a Value> {
        let found = self.fields.iter().find(|(name, _)| name == key);
        found.map(|(_, value)| value)
    }

    pub(crate) fn optional(&self, key: &str) -> Option<&'a Value> {
        self.raw(key).filter(|value| !matches!(value, Value::Null))
    }

    pub(crate) fn required(&self, key: &str) -> Result<&'a Value, String> {
        self.optional(key)
            .ok_or_else(|| format!("{} needs \"{key}\"; add it", self.what))
    }

    pub(crate) fn name(&self, key: &str) -> Result<String, String> {
        name(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn name_or(&self, key: &str) -> Result<Option<String>, String> {
        let found = self.optional(key);
        found.map(|value| name(value, &self.inner(key))).transpose()
    }

    pub(crate) fn text(&self, key: &str) -> Result<String, String> {
        text(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn text_or(&self, key: &str) -> Result<Option<String>, String> {
        let found = self.optional(key);
        found.map(|value| text(value, &self.inner(key))).transpose()
    }

    pub(crate) fn whole(&self, key: &str) -> Result<u64, String> {
        whole(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn whole_or(&self, key: &str) -> Result<Option<u64>, String> {
        let found = self.optional(key);
        found
            .map(|value| whole(value, &self.inner(key)))
            .transpose()
    }

    pub(crate) fn count(&self, key: &str) -> Result<u32, String> {
        count(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn count_or(&self, key: &str) -> Result<Option<u32>, String> {
        let found = self.optional(key);
        found
            .map(|value| count(value, &self.inner(key)))
            .transpose()
    }

    pub(crate) fn time(&self, key: &str) -> Result<i64, String> {
        time(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn number_or(&self, key: &str) -> Result<Option<f64>, String> {
        let found = self.optional(key);
        found
            .map(|value| number(value, &self.inner(key)))
            .transpose()
    }

    pub(crate) fn flag_or(&self, key: &str) -> Result<Option<bool>, String> {
        let found = self.optional(key);
        found.map(|value| flag(value, &self.inner(key))).transpose()
    }

    pub(crate) fn list(&self, key: &str) -> Result<&'a [Value], String> {
        let value = self.required(key)?;
        value
            .as_array()
            .ok_or_else(|| format!("{} must be a list; write it as [ ... ]", self.inner(key)))
    }

    pub(crate) fn names(&self, key: &str) -> Result<Vec<String>, String> {
        let items = self.list(key)?;
        let named = items.iter().enumerate();
        named
            .map(|(index, item)| name(item, &format!("{}[{index}]", self.inner(key))))
            .collect()
    }

    pub(crate) fn duration(&self, key: &str) -> Result<u64, String> {
        span(self.required(key)?, &self.inner(key))
    }

    pub(crate) fn duration_or(&self, key: &str) -> Result<Option<u64>, String> {
        let found = self.optional(key);
        found.map(|value| span(value, &self.inner(key))).transpose()
    }
}

pub(crate) fn name(value: &Value, what: &str) -> Result<String, String> {
    let written = text(value, what)?;
    if written.trim().is_empty() {
        return Err(format!("{what} must not be empty; give it a name"));
    }
    if written.chars().any(char::is_control) {
        return Err(format!(
            "{what} holds a control character; use printable characters only"
        ));
    }
    Ok(written)
}

pub(crate) fn text(value: &Value, what: &str) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("{what} must be a string; write it between quotes"))
}

pub(crate) fn number(value: &Value, what: &str) -> Result<f64, String> {
    match value.as_f64() {
        Some(number) if number.is_finite() => Ok(number),
        _ => Err(format!("{what} must be a number")),
    }
}

pub(crate) fn whole(value: &Value, what: &str) -> Result<u64, String> {
    let number = number(value, what)?;
    if number < 0.0 || number.fract() != 0.0 || number > LARGEST as f64 {
        return Err(format!(
            "{what} must be a whole number from 0 to {LARGEST}; {number} is not"
        ));
    }
    Ok(number as u64)
}

pub(crate) fn count(value: &Value, what: &str) -> Result<u32, String> {
    let whole = whole(value, what)?;
    u32::try_from(whole).map_err(|_| format!("{what} must be at most {}", u32::MAX))
}

pub(crate) fn time(value: &Value, what: &str) -> Result<i64, String> {
    let number = number(value, what)?;
    let limit = LARGEST as f64;
    if number.fract() != 0.0 || number.abs() > limit {
        return Err(format!(
            "{what} must be a time in whole milliseconds since 1970; {number} is not"
        ));
    }
    Ok(number as i64)
}

pub(crate) fn flag(value: &Value, what: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{what} must be true or false")),
    }
}

pub(crate) fn span(value: &Value, what: &str) -> Result<u64, String> {
    match value {
        Value::String(written) => duration(written).map_err(|error| format!("{what}: {error}")),
        _ => whole(value, what).map_err(|_| {
            format!("{what} must be milliseconds or a duration such as \"500ms\", \"30s\", \"5m\", \"2h\" or \"7d\"")
        }),
    }
}

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields
        .into_iter()
        .map(|(key, value)| (key.to_string(), value));
    Value::Object(owned.collect())
}

pub(crate) fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

pub(crate) fn unsigned(number: u64) -> Value {
    Value::Number(number as f64)
}

pub(crate) fn signed(number: i64) -> Value {
    Value::Number(number as f64)
}

pub(crate) fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|item| string(item)).collect())
}

#[cfg(test)]
mod tests;

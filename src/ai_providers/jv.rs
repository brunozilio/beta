use json::Value;

static NULL: Value = Value::Null;

pub trait Jv {
    fn at(&self, key: &str) -> &Value;
    fn text(&self, key: &str) -> &str;
    fn list(&self, key: &str) -> &[Value];
    fn number(&self, key: &str) -> Option<f64>;
    fn count(&self, key: &str) -> u64;
    fn is_object(&self) -> bool;
    fn as_text(&self) -> &str;
    fn as_list(&self) -> &[Value];
    fn set(&mut self, key: &str, value: Value);
    fn remove(&mut self, key: &str) -> Option<Value>;
    fn field_mut(&mut self, key: &str) -> Option<&mut Value>;
}

impl Jv for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }

    fn text(&self, key: &str) -> &str {
        self.at(key).as_text()
    }

    fn list(&self, key: &str) -> &[Value] {
        self.at(key).as_list()
    }

    fn number(&self, key: &str) -> Option<f64> {
        self.at(key).as_f64()
    }

    fn count(&self, key: &str) -> u64 {
        count_of(self.at(key))
    }

    fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    fn as_text(&self) -> &str {
        self.as_str().unwrap_or("")
    }

    fn as_list(&self) -> &[Value] {
        self.as_array().unwrap_or(&[])
    }

    fn set(&mut self, key: &str, value: Value) {
        let Value::Object(fields) = self else { return };
        match fields.iter_mut().find(|(known, _)| known == key) {
            Some(found) => found.1 = value,
            None => fields.push((key.to_string(), value)),
        }
    }

    fn remove(&mut self, key: &str) -> Option<Value> {
        let Value::Object(fields) = self else {
            return None;
        };
        let at = fields.iter().position(|(known, _)| known == key)?;
        Some(fields.remove(at).1)
    }

    fn field_mut(&mut self, key: &str) -> Option<&mut Value> {
        let Value::Object(fields) = self else {
            return None;
        };
        fields
            .iter_mut()
            .find(|(known, _)| known == key)
            .map(|(_, value)| value)
    }
}

pub fn count_of(value: &Value) -> u64 {
    match value {
        Value::Number(n) if *n >= 0.0 && n.is_finite() => *n as u64,
        _ => 0,
    }
}

pub fn parse(text: &str) -> Option<Value> {
    json::parse(text).ok()
}

pub trait Jx {
    fn jx(self) -> Value;
}

impl Jx for Value {
    fn jx(self) -> Value {
        self
    }
}

impl Jx for &str {
    fn jx(self) -> Value {
        Value::String(self.to_string())
    }
}

impl Jx for String {
    fn jx(self) -> Value {
        Value::String(self)
    }
}

impl Jx for &String {
    fn jx(self) -> Value {
        Value::String(self.clone())
    }
}

impl Jx for bool {
    fn jx(self) -> Value {
        Value::Bool(self)
    }
}

impl Jx for u64 {
    fn jx(self) -> Value {
        Value::Number(self as f64)
    }
}

impl Jx for f64 {
    fn jx(self) -> Value {
        Value::Number(self)
    }
}

impl Jx for Vec<Value> {
    fn jx(self) -> Value {
        Value::Array(self)
    }
}

impl<T: Jx> Jx for Option<T> {
    fn jx(self) -> Value {
        self.map_or(Value::Null, Jx::jx)
    }
}

#[macro_export]
macro_rules! obj {
    ($($key:expr => $value:expr),* $(,)?) => {
        json::Value::Object(vec![$(($key.to_string(), $crate::ai_providers::jv::Jx::jx($value))),*])
    };
}

#[macro_export]
macro_rules! arr {
    ($($value:expr),* $(,)?) => {
        json::Value::Array(vec![$($crate::ai_providers::jv::Jx::jx($value)),*])
    };
}

pub fn strings(values: &[String]) -> Value {
    Value::Array(values.iter().map(|each| each.jx()).collect())
}

pub fn to_text(value: &Value) -> String {
    value.to_json()
}

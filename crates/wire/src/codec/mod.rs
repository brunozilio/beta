mod event;
mod fields;
mod interned;
mod model;
mod ports;
mod price;
mod provider;
#[cfg(test)]
mod tests;
mod turn;

pub use fields::{Fields, get, list, pairs, pairs_of, text};
pub use interned::{INTERNED_LIMIT, interned};
pub use ports::index;

use json::Value;

pub trait Wire: Sized {
    fn put(&self) -> Value;
    fn take(value: &Value) -> Result<Self, String>;
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Wire::put).collect())
    }

    fn take(value: &Value) -> Result<Self, String> {
        list(value)?.iter().map(T::take).collect()
    }
}

impl<T: Wire> Wire for Option<T> {
    fn put(&self) -> Value {
        self.as_ref().map_or(Value::Null, Wire::put)
    }

    fn take(value: &Value) -> Result<Self, String> {
        match value {
            Value::Null => Ok(None),
            some => T::take(some).map(Some),
        }
    }
}

impl Wire for String {
    fn put(&self) -> Value {
        Value::String(self.clone())
    }

    fn take(value: &Value) -> Result<Self, String> {
        text(value).map(str::to_string)
    }
}

impl Wire for u64 {
    fn put(&self) -> Value {
        Value::Number(*self as f64)
    }

    fn take(value: &Value) -> Result<Self, String> {
        crate::peer::whole(value).ok_or_else(|| "expected a whole number".to_string())
    }
}

impl Wire for f64 {
    fn put(&self) -> Value {
        Value::Number(*self)
    }

    fn take(value: &Value) -> Result<Self, String> {
        value
            .as_f64()
            .ok_or_else(|| "expected a number".to_string())
    }
}

impl Wire for bool {
    fn put(&self) -> Value {
        Value::Bool(*self)
    }

    fn take(value: &Value) -> Result<Self, String> {
        match value {
            Value::Bool(flag) => Ok(*flag),
            _ => Err("expected true or false".to_string()),
        }
    }
}

impl Wire for Value {
    fn put(&self) -> Value {
        self.clone()
    }

    fn take(value: &Value) -> Result<Self, String> {
        Ok(value.clone())
    }
}

pub fn put<T: Wire>(value: &T) -> Value {
    value.put()
}

pub fn take<T: Wire>(value: &Value) -> Result<T, String> {
    T::take(value)
}

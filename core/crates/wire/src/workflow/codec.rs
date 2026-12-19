mod contracts;
mod hook;
mod span;
mod status;
mod step;

pub use hook::Context;
pub use sdk::workflow::fields::{Fields, LIST_LIMIT, NAME_LIMIT, TEXT_LIMIT};

use json::Value;
use sdk::workflow::fields;

pub trait Wire: Sized {
    fn put(&self) -> Value;
    fn take(value: &Value) -> Result<Self, String>;
}

impl<T: Wire> Wire for Vec<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Wire::put).collect())
    }

    fn take(value: &Value) -> Result<Self, String> {
        let items = fields::list(value, "the list")?.iter().enumerate();
        let at = |(index, item): (usize, &Value)| {
            T::take(item).map_err(|error| format!("item {index}: {error}"))
        };
        items.map(at).collect()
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

pub fn put<T: Wire>(value: &T) -> Value {
    value.put()
}

pub fn take<T: Wire>(value: &Value) -> Result<T, String> {
    T::take(value)
}

#[cfg(test)]
mod tests;

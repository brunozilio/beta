mod contracts;
pub mod fields;
mod hook;
mod span;
mod status;
mod step;

pub use fields::Fields;
pub use hook::Context;

use json::Value;

pub const NAME_LIMIT: usize = 1024;
pub const TEXT_LIMIT: usize = 1024 * 1024;
pub const LIST_LIMIT: usize = 1_000_000;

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

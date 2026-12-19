use super::Answer;
use json::Value;

const LARGEST_ID: f64 = 9_007_199_254_740_991.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Fault {
    pub message: String,
    pub data: Value,
}

impl From<String> for Fault {
    fn from(message: String) -> Self {
        Fault {
            message,
            data: Value::Null,
        }
    }
}

impl From<&str> for Fault {
    fn from(message: &str) -> Self {
        Fault::from(message.to_string())
    }
}

impl From<Fault> for String {
    fn from(fault: Fault) -> Self {
        fault.message
    }
}

pub fn whole(value: &Value) -> Option<u64> {
    let number = value.as_f64()?;
    let fits = (0.0..=LARGEST_ID).contains(&number) && number.fract() == 0.0;
    fits.then_some(number as u64)
}

fn number(value: u64) -> Value {
    Value::Number(value as f64)
}

fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_string(), value)
}

pub fn request_of(id: u64, method: &str, params: Value, within: Option<u64>) -> Value {
    let mut fields = vec![
        field("id", number(id)),
        field("method", Value::String(method.to_string())),
        field("params", params),
    ];
    if let Some(within) = within {
        fields.push(field("within", number(within)));
    }
    Value::Object(fields)
}

pub fn reply_of(id: u64, answer: Answer) -> Value {
    let outcome = match answer {
        Ok(result) => field("result", result),
        Err(fault) => {
            let mut error = vec![field("message", Value::String(fault.message))];
            if fault.data != Value::Null {
                error.push(field("data", fault.data));
            }
            field("error", Value::Object(error))
        }
    };
    Value::Object(vec![field("id", number(id)), outcome])
}

pub fn answer_of(message: &Value) -> Answer {
    match message.get("error") {
        Some(error) => Err(Fault {
            message: error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("the other side failed without saying why")
                .to_string(),
            data: error.get("data").cloned().unwrap_or(Value::Null),
        }),
        None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
    }
}

pub fn framed(message: &Value) -> String {
    let mut text = message.to_json();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests;

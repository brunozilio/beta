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
                .unwrap_or("the plugin failed without saying why")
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
mod tests {
    use super::{Fault, answer_of, reply_of, request_of, whole};
    use json::Value;

    #[test]
    fn only_whole_numbers_in_range_are_ids() {
        assert_eq!(whole(&Value::Number(7.0)), Some(7));
        assert_eq!(whole(&Value::Number(-1.0)), None);
        assert_eq!(whole(&Value::Number(1.5)), None);
        assert_eq!(whole(&Value::Number(1e300)), None);
        assert_eq!(whole(&Value::String("7".into())), None);
    }

    #[test]
    fn a_reverse_request_names_the_call_it_belongs_to() {
        let request = request_of(3, "clock.now_ms", Value::Null, Some(9));
        assert_eq!(
            request.to_json(),
            r#"{"id":3,"method":"clock.now_ms","params":null,"within":9}"#
        );
    }

    #[test]
    fn a_fault_crosses_the_wire_with_its_data() {
        let fault = Fault {
            message: "sign in again".into(),
            data: json::parse(r#"{"kind":"unauthorized"}"#).unwrap(),
        };
        let back = answer_of(&reply_of(1, Err(fault.clone())));
        assert_eq!(back, Err(fault));
        assert_eq!(
            answer_of(&reply_of(2, Ok(Value::Bool(true)))),
            Ok(Value::Bool(true))
        );
    }
}

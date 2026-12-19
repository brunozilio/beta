use super::Wire;
use json::Value;
use sdk::workflow::definition::json as definition;
use sdk::workflow::fields::{Fields, object, optional, signed, unsigned};
use sdk::workflow::{Definition, Diff, Entry, Event, Failure, Outcome, Policy, Tally};

impl Wire for Definition {
    fn put(&self) -> Value {
        definition::write(self)
    }

    fn take(value: &Value) -> Result<Self, String> {
        definition::read(value)
    }
}

macro_rules! own_json {
    ($($kind:ty),*) => {
        $(impl Wire for $kind {
            fn put(&self) -> Value {
                self.to_json()
            }

            fn take(value: &Value) -> Result<Self, String> {
                <$kind>::from_json(value)
            }
        })*
    };
}

own_json!(Entry, Event, Failure, Outcome, Diff, Policy);

impl Wire for Result<Value, Failure> {
    fn put(&self) -> Value {
        match self {
            Ok(output) => object(vec![("output", output.clone())]),
            Err(failure) => object(vec![("failure", failure.to_json())]),
        }
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "the step's answer", &["output", "failure"])?;
        match (fields.raw("output"), fields.optional("failure")) {
            (Some(output), None) => Ok(Ok(output.clone())),
            (None, Some(failure)) => Failure::from_json(failure).map(Err),
            _ => Err(
                "the step's answer needs either \"output\" or \"failure\", not both; send one"
                    .to_string(),
            ),
        }
    }
}

impl Wire for Tally {
    fn put(&self) -> Value {
        object(vec![
            ("failures", unsigned(u64::from(self.failures))),
            ("opened", optional(self.opened, signed)),
        ])
    }

    fn take(value: &Value) -> Result<Self, String> {
        let fields = Fields::of(value, "tally", &["failures", "opened"])?;
        Ok(Tally {
            failures: fields.count("failures")?,
            opened: fields.time_or("opened")?,
        })
    }
}

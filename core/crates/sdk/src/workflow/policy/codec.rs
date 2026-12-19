use super::{Breaker, Policy, Retry};
use crate::workflow::fields::{Fields, object, string, unsigned};
use json::Value;

const POLICY: [&str; 4] = ["retry", "start_to_close", "schedule_to_close", "breaker"];
const RETRY: [&str; 5] = ["max_attempts", "initial", "factor", "max", "jitter"];
const BREAKER: [&str; 3] = ["key", "failures", "cooldown"];

impl Policy {
    pub fn from_json(value: &Value) -> Result<Policy, String> {
        let fields = Fields::of(value, "policy", &POLICY)?;
        let retry = match fields.optional("retry") {
            Some(retry) => Retry::read(retry, &fields.inner("retry"))?,
            None => Retry::default(),
        };
        let breaker = fields.optional("breaker");
        let breaker = breaker.map(|breaker| Breaker::read(breaker, &fields.inner("breaker")));
        let policy = Policy {
            retry,
            start_to_close: fields.duration_or("start_to_close")?,
            schedule_to_close: fields.duration_or("schedule_to_close")?,
            breaker: breaker.transpose()?,
        };
        for (key, bound) in [
            ("start_to_close", policy.start_to_close),
            ("schedule_to_close", policy.schedule_to_close),
        ] {
            if bound == Some(0) {
                return Err(format!(
                    "policy.{key} must be longer than 0 ms; remove it to set no bound"
                ));
            }
        }
        Ok(policy)
    }

    pub fn to_json(&self) -> Value {
        let mut fields = vec![("retry", self.retry.to_json())];
        if let Some(bound) = self.start_to_close {
            fields.push(("start_to_close", unsigned(bound)));
        }
        if let Some(bound) = self.schedule_to_close {
            fields.push(("schedule_to_close", unsigned(bound)));
        }
        if let Some(breaker) = &self.breaker {
            fields.push(("breaker", breaker.to_json()));
        }
        object(fields)
    }
}

impl Retry {
    fn read(value: &Value, what: &str) -> Result<Retry, String> {
        let fields = Fields::of(value, what, &RETRY)?;
        let default = Retry::default();
        let retry = Retry {
            max_attempts: fields
                .count_or("max_attempts")?
                .unwrap_or(default.max_attempts),
            initial: fields.duration_or("initial")?.unwrap_or(default.initial),
            factor: fields.number_or("factor")?.unwrap_or(default.factor),
            max: fields.duration_or("max")?.unwrap_or(default.max),
            jitter: fields.number_or("jitter")?.unwrap_or(default.jitter),
        };
        if retry.max_attempts == 0 {
            return Err(format!(
                "{what}.max_attempts must be at least 1, the first attempt"
            ));
        }
        if retry.factor < 1.0 {
            return Err(format!(
                "{what}.factor must be at least 1 so delays never shrink"
            ));
        }
        if !(0.0..=1.0).contains(&retry.jitter) {
            return Err(format!("{what}.jitter must be between 0 and 1"));
        }
        if retry.initial > retry.max {
            return Err(format!(
                "{what}.initial must not be longer than {what}.max; raise max or lower initial"
            ));
        }
        Ok(retry)
    }

    fn to_json(&self) -> Value {
        object(vec![
            ("max_attempts", unsigned(u64::from(self.max_attempts))),
            ("initial", unsigned(self.initial)),
            ("factor", Value::Number(self.factor)),
            ("max", unsigned(self.max)),
            ("jitter", Value::Number(self.jitter)),
        ])
    }
}

impl Breaker {
    fn read(value: &Value, what: &str) -> Result<Breaker, String> {
        let fields = Fields::of(value, what, &BREAKER)?;
        let breaker = Breaker {
            key: fields.name("key")?,
            failures: fields.count("failures")?,
            cooldown: fields.duration("cooldown")?,
        };
        if breaker.failures == 0 {
            return Err(format!(
                "{what}.failures must be at least 1, the failures in a row that open it"
            ));
        }
        Ok(breaker)
    }

    fn to_json(&self) -> Value {
        object(vec![
            ("key", string(&self.key)),
            ("failures", unsigned(u64::from(self.failures))),
            ("cooldown", unsigned(self.cooldown)),
        ])
    }
}

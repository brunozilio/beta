use super::frame::{Decoder, encode};
use json::Value;
use sdk::ports::{Clock, Process};

const CLOSE_WAIT_MS: u64 = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Silent,
    Refused(String),
    Broken(String),
}

pub struct Rpc {
    process: Box<dyn Process>,
    decoder: Decoder,
    last: u64,
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn message(fields: Vec<(&str, Value)>) -> Value {
    let mut all = vec![("jsonrpc".to_string(), text("2.0"))];
    all.extend(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value)),
    );
    Value::Object(all)
}

fn reply_to(request: &Value) -> Value {
    let asked = request
        .get("params")
        .and_then(|params| params.get("items"))
        .and_then(Value::as_array);
    let result = match request.get("method").and_then(Value::as_str) {
        Some("workspace/configuration") => {
            Value::Array(vec![Value::Null; asked.map_or(0, <[Value]>::len)])
        }
        _ => Value::Null,
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    message(vec![("id", id), ("result", result)])
}

fn failure(method: &str, error: &Value) -> String {
    let said = error.get("message").and_then(Value::as_str).unwrap_or("");
    format!("the language server refused {method}: {said}")
}

impl Rpc {
    pub fn new(process: Box<dyn Process>) -> Rpc {
        Rpc {
            process,
            decoder: Decoder::default(),
            last: 0,
        }
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let sent = message(vec![("method", text(method)), ("params", params)]);
        self.process.write(&encode(&sent))
    }

    fn send(&mut self, method: &str, params: Value) -> Result<f64, String> {
        self.last += 1;
        let id = self.last as f64;
        let fields = vec![
            ("id", Value::Number(id)),
            ("method", text(method)),
            ("params", params),
        ];
        self.process.write(&encode(&message(fields)))?;
        Ok(id)
    }

    pub fn request(
        &mut self,
        clock: &dyn Clock,
        timeout_ms: u64,
        call: (&str, Value),
        heard: &mut dyn FnMut(&Value),
    ) -> Result<Value, Failure> {
        let (method, params) = call;
        let id = self.send(method, params).map_err(Failure::Broken)?;
        let answered = self.until(clock, timeout_ms, &mut |incoming| {
            let mine = incoming.get("id").and_then(Value::as_f64) == Some(id);
            if !mine && incoming.get("method").is_some() {
                heard(incoming);
            }
            mine
        });
        let answer = answered.map_err(Failure::Broken)?.ok_or(Failure::Silent)?;
        match answer.get("error") {
            Some(error) if *error != Value::Null => Err(Failure::Refused(failure(method, error))),
            _ => Ok(answer.get("result").cloned().unwrap_or(Value::Null)),
        }
    }

    pub fn until(
        &mut self,
        clock: &dyn Clock,
        timeout_ms: u64,
        done: &mut dyn FnMut(&Value) -> bool,
    ) -> Result<Option<Value>, String> {
        let end = clock.now_ms().saturating_add(timeout_ms as i64);
        loop {
            if let Some(incoming) = self.decoder.next()? {
                let asks = incoming.get("id").is_some() && incoming.get("method").is_some();
                if asks {
                    self.process.write(&encode(&reply_to(&incoming)))?;
                } else if done(&incoming) {
                    return Ok(Some(incoming));
                }
                continue;
            }
            let left = end.saturating_sub(clock.now_ms());
            let bytes = if left > 0 {
                self.process.read(left as u64)?
            } else {
                Vec::new()
            };
            if bytes.is_empty() {
                return Ok(None);
            }
            self.decoder.push(&bytes);
        }
    }
}

impl Drop for Rpc {
    fn drop(&mut self) {
        if self.send("shutdown", Value::Null).is_ok() {
            let _ = self.process.read(CLOSE_WAIT_MS);
            let _ = self.notify("exit", Value::Null);
        }
    }
}

#[cfg(test)]
mod tests;

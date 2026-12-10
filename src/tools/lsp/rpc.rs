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
mod tests {
    use super::*;
    use crate::tools::lsp::testing::Wire;
    use json::parse;
    use testkit::Bench;

    fn rpc(wire: &Wire) -> Rpc {
        Rpc::new(Box::new(wire.clone()))
    }

    #[test]
    fn a_request_gets_the_answer_with_its_own_id_and_hears_the_notifications_before_it() {
        let wire = Wire::default();
        wire.says(r#"{"jsonrpc":"2.0","id":7,"result":"stale"}"#);
        wire.says(r#"{"jsonrpc":"2.0","method":"window/logMessage","params":{}}"#);
        wire.says(r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#);
        let mut heard = Vec::new();
        let answer = rpc(&wire)
            .request(&Bench::default(), 1000, ("x/y", Value::Null), &mut |each| {
                heard.push(each.clone())
            })
            .unwrap();
        assert_eq!(answer, parse(r#"{"ok":true}"#).unwrap());
        assert_eq!(heard.len(), 1);
        assert_eq!(
            wire.sent()[0],
            r#"{"jsonrpc":"2.0","id":1,"method":"x/y","params":null}"#
        );
    }

    #[test]
    fn a_question_from_the_server_is_answered_so_it_does_not_wait() {
        let wire = Wire::default();
        let asked = r#"{"jsonrpc":"2.0","id":"c1","method":"workspace/configuration","params":{"items":[{},{}]}}"#;
        wire.says(asked);
        wire.says(r#"{"jsonrpc":"2.0","id":1,"result":null}"#);
        rpc(&wire)
            .request(&Bench::default(), 1000, ("x", Value::Null), &mut |_| {})
            .unwrap();
        assert_eq!(
            wire.sent()[1],
            r#"{"jsonrpc":"2.0","id":"c1","result":[null,null]}"#
        );
    }

    #[test]
    fn a_refusal_or_silence_is_an_error_that_names_the_request() {
        let wire = Wire::default();
        wire.says(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"unknown"}}"#);
        let mut rpc = rpc(&wire);
        let refused = rpc.request(&Bench::default(), 1000, ("a/b", Value::Null), &mut |_| {});
        assert_eq!(
            refused,
            Err(Failure::Refused(
                "the language server refused a/b: unknown".to_string()
            ))
        );
        let silent = rpc.request(&Bench::default(), 1000, ("c/d", Value::Null), &mut |_| {});
        assert_eq!(silent, Err(Failure::Silent));
    }

    #[test]
    fn a_server_that_stopped_is_broken_and_a_dropped_one_is_shut_down() {
        let wire = Wire::default();
        wire.ends();
        let mut rpc = rpc(&wire);
        let broken = rpc.request(&Bench::default(), 1000, ("a", Value::Null), &mut |_| {});
        assert!(matches!(broken, Err(Failure::Broken(_))));
        drop(rpc);
        let sent = wire.sent();
        assert!(sent[1].contains(r#""method":"shutdown""#));
        assert!(sent[2].contains(r#""method":"exit""#));
    }

    #[test]
    fn a_notification_carries_no_id() {
        let wire = Wire::default();
        rpc(&wire)
            .notify("initialized", parse("{}").unwrap())
            .unwrap();
        assert_eq!(
            wire.sent()[0],
            r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#
        );
    }
}

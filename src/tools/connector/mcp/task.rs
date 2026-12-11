use super::Conn;
use super::elicit::{Person, answered};
use super::notify::Heard;
use super::rpc::{object, string, text};
use json::Value;

const LONGEST_WAIT_MS: i64 = 4 * 60 * 60 * 1000;
const SLOWEST_POLL_S: u64 = 60;

fn id_only(id: &str) -> Value {
    object(vec![("taskId", string(id))])
}

fn failed(state: &Value, id: &str) -> String {
    let error = state
        .get("error")
        .map_or("", |error| text(error, "message"));
    let said = match (error, text(state, "statusMessage")) {
        ("", "") => "it gave no reason",
        ("", status) => status,
        (error, _) => error,
    };
    format!("the task {id} failed: {said}")
}

fn pause(state: &Value) -> u64 {
    let wanted = state.get("pollIntervalMs").and_then(Value::as_f64);
    let seconds = (wanted.unwrap_or(1000.0) / 1000.0).ceil() as u64;
    seconds.clamp(1, SLOWEST_POLL_S)
}

impl Conn<'_> {
    fn cancel(&mut self, id: &str, why: &str) -> String {
        let asked = self.request("tasks/cancel", id_only(id));
        let sent = match asked {
            Ok(_) => "the server was asked to cancel it",
            Err(_) => "the server did not take the cancel",
        };
        format!("{why}; {sent} (task {id})")
    }

    fn answer(
        &mut self,
        (id, state): (&str, &Value),
        person: &Person,
        done: &mut Vec<String>,
    ) -> Result<(), String> {
        let requests = state.get("inputRequests").and_then(Value::as_object);
        let fresh: Vec<(String, Value)> = requests
            .unwrap_or_default()
            .iter()
            .filter(|(key, _)| !done.contains(key))
            .cloned()
            .collect();
        if fresh.is_empty() {
            person.clock.sleep(pause(state));
            return Ok(());
        }
        let responses = answered(person, &Value::Object(fresh.clone()))?;
        done.extend(fresh.into_iter().map(|(key, _)| key));
        let params = object(vec![("taskId", string(id)), ("inputResponses", responses)]);
        self.request("tasks/update", params).map(|_| ())
    }

    fn waited(
        &mut self,
        (id, state): (&str, &Value),
        person: &Person,
        listening: &mut bool,
    ) -> Option<Value> {
        if *listening {
            match self.listened(id, &|| person.front.cancelled()) {
                Heard::Changed(state) => return Some(state),
                Heard::Quiet => return None,
                Heard::Deaf => {
                    *listening = false;
                    return None;
                }
            }
        }
        person.clock.sleep(pause(state));
        None
    }

    pub fn awaited(&mut self, created: &Value, person: &Person) -> Result<Value, String> {
        let id = text(created, "taskId").to_string();
        if id.is_empty() {
            return Err(format!("{} started a task without an id", person.who));
        }
        let started = person.clock.now_ms();
        let mut done = Vec::new();
        let mut listening = self.modern();
        let mut state = created.clone();
        loop {
            match text(&state, "status") {
                "completed" => return Ok(state.get("result").cloned().unwrap_or(Value::Null)),
                "failed" => return Err(failed(&state, &id)),
                "cancelled" => return Err(format!("{} cancelled the task {id}", person.who)),
                "input_required" => self.answer((&id, &state), person, &mut done)?,
                _ if person.front.cancelled() => {
                    return Err(self.cancel(&id, "the call was stopped"));
                }
                _ if person.clock.now_ms() - started > LONGEST_WAIT_MS => {
                    return Err(self.cancel(&id, "the task ran for more than four hours"));
                }
                _ => {
                    if let Some(heard) = self.waited((&id, &state), person, &mut listening) {
                        state = heard;
                        continue;
                    }
                }
            }
            state = self.request("tasks/get", id_only(&id))?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{answering, modern};
    use super::*;
    use testkit::Fixed;

    #[test]
    fn a_task_is_polled_until_it_completes_and_its_result_is_the_call_result() {
        let http = modern(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"working","pollIntervalMs":3000}}"#,
            r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32601,"message":"Method not found"}}"#,
            r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"working","pollIntervalMs":3000}}"#,
            r#"{"jsonrpc":"2.0","id":5,"result":{"resultType":"complete","taskId":"t-1","status":"completed","result":{"content":[{"type":"text","text":"Hello, Luca!"}],"isError":false}}}"#,
        ]);
        let front = answering(None);
        let clock = testkit::Bench::default();
        let person = Person {
            front: &front,
            clock: &clock,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let out = conn.call("hello", Value::Null, &person).unwrap();
        assert_eq!(out, "Hello, Luca!");
        let calls = http.calls.lock().unwrap();
        assert!(calls[1].2.contains(TASK_DECLARED));
        assert!(calls[2].2.contains(r#""method":"subscriptions/listen""#));
        assert!(calls[3].2.contains(r#""method":"tasks/get""#));
        assert!(calls[3].1.contains(&("Mcp-Name".into(), "t-1".into())));
        assert!(calls[4].2.contains(r#""method":"tasks/get""#));
        assert_eq!(calls.len(), 5);
        assert_eq!(clock.slept(), 3);
    }

    const STARTED: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"working"}}"#;

    fn listened(rest: &str) -> String {
        let ack = r#"{"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged","params":{"_meta":{"io.modelcontextprotocol/subscriptionId":3},"notifications":{"taskIds":["t-1"]}}}"#;
        format!("data: {ack}\n\n{rest}")
    }

    const DONE: &str = r#"data: {"jsonrpc":"2.0","method":"notifications/tasks","params":{"taskId":"t-1","status":"completed","result":{"content":[{"type":"text","text":"Hello, Luca!"}],"isError":false}}}

"#;

    #[test]
    fn a_task_whose_server_notifies_its_end_is_answered_without_polling() {
        let http = modern(&[STARTED, &listened(DONE)]);
        let front = answering(None);
        let clock = testkit::Bench::default();
        let person = Person {
            front: &front,
            clock: &clock,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let out = conn.call("hello", Value::Null, &person).unwrap();
        assert_eq!(out, "Hello, Luca!");
        let calls = http.calls.lock().unwrap();
        assert_eq!(calls.len(), 3);
        assert!(
            calls[2]
                .2
                .contains(r#""notifications":{"taskIds":["t-1"]}"#)
        );
        assert!(calls[2].2.contains(TASK_DECLARED));
        assert!(
            calls[2]
                .1
                .contains(&("Mcp-Method".into(), "subscriptions/listen".into()))
        );
        assert_eq!(clock.slept(), 0);
    }

    #[test]
    fn a_quiet_window_is_checked_with_one_poll_and_the_task_is_listened_to_again() {
        let working = r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"working"}}"#;
        let http = modern(&[STARTED, &listened(""), working, &listened(DONE)]);
        let front = answering(None);
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let out = conn.call("hello", Value::Null, &person).unwrap();
        assert_eq!(out, "Hello, Luca!");
        let calls = http.calls.lock().unwrap();
        let methods: Vec<bool> = calls
            .iter()
            .map(|call| call.2.contains("subscriptions/listen"))
            .collect();
        assert_eq!(methods, [false, false, true, false, true]);
    }

    #[test]
    fn a_notice_about_another_task_or_one_not_acknowledged_is_not_taken() {
        let other = DONE.replace("t-1", "t-2");
        let http = modern(&[
            STARTED,
            &other,
            r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"failed","statusMessage":"disk full"}}"#,
        ]);
        let front = answering(None);
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let error = conn.call("hello", Value::Null, &person).unwrap_err();
        assert_eq!(error, "the task t-1 failed: disk full");
    }

    const TASK_DECLARED: &str = r#""io.modelcontextprotocol/tasks":{}"#;

    #[test]
    fn a_task_that_needs_input_asks_the_person_once_and_sends_the_answer() {
        let http = modern(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"input_required","inputRequests":{"name":{"method":"elicitation/create","params":{"message":"Your name?","requestedSchema":{"type":"object","properties":{"name":{"type":"string"}}}}}}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete"}}"#,
            r#"{"jsonrpc":"2.0","id":4,"result":{"taskId":"t-1","status":"input_required","inputRequests":{"name":{"method":"elicitation/create","params":{}}}}}"#,
            r#"{"jsonrpc":"2.0","id":5,"result":{"taskId":"t-1","status":"failed","error":{"code":-32603,"message":"rate limited"}}}"#,
        ]);
        let front = answering(Some(&[&["Luca"]]));
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let error = conn.call("hello", Value::Null, &person).unwrap_err();
        assert_eq!(error, "the task t-1 failed: rate limited");
        let calls = http.calls.lock().unwrap();
        assert!(calls[2].2.contains(r#""method":"tasks/update""#));
        assert!(calls[2].2.contains(
            r#""inputResponses":{"name":{"action":"accept","content":{"name":"Luca"}}}"#
        ));
        assert_eq!(front.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_stopped_call_asks_the_server_to_cancel_its_task() {
        let http = modern(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-9","status":"working"}}"#,
            r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete"}}"#,
        ]);
        let mut front = answering(None);
        front.stopped = true;
        let person = Person {
            front: &front,
            clock: &Fixed,
            who: "docs",
        };
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let error = conn.call("slow", Value::Null, &person).unwrap_err();
        assert!(error.contains("stopped") && error.contains("asked to cancel"));
        assert!(http.calls.lock().unwrap()[2].2.contains("tasks/cancel"));
    }
}

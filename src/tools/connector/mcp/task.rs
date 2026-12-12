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
mod tests;

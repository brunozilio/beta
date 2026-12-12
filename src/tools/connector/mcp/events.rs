use super::rpc::{messages, object, string, text};
use super::{Conn, EVENTS, MAX_PAGES};
use json::Value;

const HEARTBEAT_MS: f64 = 5_000.0;
const STREAM_WINDOW_S: u64 = 30;
const EVENT: &str = "notifications/events/event";
const ACTIVE: &str = "notifications/events/active";
const HEARTBEAT: &str = "notifications/events/heartbeat";
const TERMINATED: &str = "notifications/events/terminated";

#[derive(Debug, Clone, PartialEq)]
pub struct EventType {
    pub name: String,
    pub description: String,
    pub delivery: Vec<String>,
    pub input: Value,
}

impl EventType {
    pub fn polled(&self) -> bool {
        self.delivery.iter().any(|mode| mode == "poll")
    }

    pub fn pushed(&self) -> bool {
        self.delivery.iter().any(|mode| mode == "push")
    }
}

pub struct Listening<'a> {
    pub name: &'a str,
    pub arguments: &'a Value,
    pub cursor: &'a str,
    pub most: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Heard {
    pub events: Vec<Value>,
    pub cursor: String,
    pub truncated: bool,
}

pub fn described_event(event: &EventType) -> String {
    format!(
        "- {} ({}): {}\n  arguments: {}",
        event.name,
        event.delivery.join(", "),
        event.description.lines().next().unwrap_or(""),
        event.input.to_json()
    )
}

fn event_type(value: &Value) -> EventType {
    let delivery = value.get("delivery").and_then(Value::as_array);
    let modes = delivery
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str);
    EventType {
        name: text(value, "name").to_string(),
        description: text(value, "description").to_string(),
        delivery: modes.map(str::to_string).collect(),
        input: value.get("inputSchema").cloned().unwrap_or(Value::Null),
    }
}

fn occurrence(params: &Value) -> Value {
    let keys = ["eventId", "name", "timestamp", "data"];
    let kept = keys.map(|key| (key, params.get(key).cloned().unwrap_or(Value::Null)));
    object(kept.to_vec())
}

fn cursor_of(cursor: &str) -> Value {
    match cursor.is_empty() {
        true => Value::Null,
        false => string(cursor),
    }
}

fn ended(seen: &str, most: usize) -> bool {
    let all = messages(seen);
    let method = |message: &Value| text(message, "method").to_string();
    let events = all
        .iter()
        .filter(|message| method(message) == EVENT)
        .count();
    let closing = all.iter().any(|message| {
        [HEARTBEAT, TERMINATED].contains(&method(message).as_str()) || message.get("id").is_some()
    });
    closing || events >= most
}

fn kept(heard: &mut Heard, message: &Value) -> Result<(), String> {
    let params = message.get("params").unwrap_or(&Value::Null);
    let method = text(message, "method");
    if method == TERMINATED && heard.events.is_empty() {
        let error = params
            .get("error")
            .map_or("", |error| text(error, "message"));
        return Err(format!("the server ended the event stream: {error}"));
    }
    if method == EVENT {
        heard.events.push(occurrence(params));
    }
    if [EVENT, ACTIVE, HEARTBEAT].contains(&method) && !text(params, "cursor").is_empty() {
        heard.cursor = text(params, "cursor").to_string();
    }
    heard.truncated |= params.get("truncated") == Some(&Value::Bool(true));
    Ok(())
}

impl Conn<'_> {
    pub fn event_types(&mut self) -> Result<Vec<EventType>, String> {
        if !self.offers(EVENTS) {
            return Ok(Vec::new());
        }
        let found = self.listed("events/list", "events", &object(Vec::new()))?;
        Ok(found.iter().map(event_type).collect())
    }

    pub fn heard(&mut self, listening: &Listening, push: bool) -> Result<Heard, String> {
        match push {
            true => self.streamed_events(listening),
            false => self.polled_events(listening),
        }
    }

    fn polled_events(&mut self, listening: &Listening) -> Result<Heard, String> {
        let mut heard = Heard {
            cursor: listening.cursor.to_string(),
            ..Heard::default()
        };
        for _ in 0..MAX_PAGES {
            let room = listening.most.saturating_sub(heard.events.len());
            let params = object(vec![
                ("name", string(listening.name)),
                ("arguments", listening.arguments.clone()),
                ("cursor", cursor_of(&heard.cursor)),
                ("maxEvents", Value::Number(room as f64)),
            ]);
            let page = self.request("events/poll", params)?;
            let events = page.get("events").and_then(Value::as_array);
            heard
                .events
                .extend(events.unwrap_or_default().iter().map(occurrence));
            if !text(&page, "cursor").is_empty() {
                heard.cursor = text(&page, "cursor").to_string();
            }
            heard.truncated |= page.get("truncated") == Some(&Value::Bool(true));
            let more = page.get("hasMore") == Some(&Value::Bool(true));
            if !more || heard.events.len() >= listening.most {
                break;
            }
        }
        Ok(heard)
    }

    fn streamed_events(&mut self, listening: &Listening) -> Result<Heard, String> {
        let params = object(vec![
            ("name", string(listening.name)),
            ("arguments", listening.arguments.clone()),
            ("cursor", cursor_of(listening.cursor)),
            ("heartbeatMs", Value::Number(HEARTBEAT_MS)),
        ]);
        let (id, body, name) = self.numbered("events/stream", params);
        let mut seen = String::new();
        let mut going = |bytes: &[u8]| {
            seen.push_str(&String::from_utf8_lossy(bytes));
            !ended(&seen, listening.most)
        };
        let window = Some(STREAM_WINDOW_S);
        let (head, text) =
            self.streamed_within(&body, ("events/stream", &name), window, &mut going)?;
        if let Some(Err(fault)) = super::rpc::answer(&text, id) {
            return Err(fault.said());
        }
        if !(200..300).contains(&head.status) {
            return Err(self.silent(head.status, &text));
        }
        let mut heard = Heard {
            cursor: listening.cursor.to_string(),
            ..Heard::default()
        };
        for message in messages(&text) {
            kept(&mut heard, &message)?;
        }
        heard.events.truncate(listening.most);
        Ok(heard)
    }
}

#[cfg(test)]
mod tests;

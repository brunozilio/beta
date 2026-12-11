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
mod tests {
    use super::super::tests::DISCOVERED;
    use super::*;
    use testkit::ScriptedHttp;

    fn server(answers: &[&str]) -> ScriptedHttp {
        let http = ScriptedHttp::default();
        let offered = DISCOVERED.replace(
            r#""io.modelcontextprotocol/tasks":{}"#,
            r#""io.modelcontextprotocol/events":{"listChanged":true}"#,
        );
        http.says(200, &offered, &[]);
        for body in answers {
            http.says(200, body, &[]);
        }
        http
    }

    fn arguments() -> Value {
        json::parse(r#"{"severity":"P1"}"#).unwrap()
    }

    #[test]
    fn event_types_say_how_they_are_delivered_and_what_they_take() {
        let http = server(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"events":[{"name":"incident.created","description":"A new incident.","delivery":["push","webhook"],"inputSchema":{"type":"object"}}]}}"#,
        ]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let types = conn.event_types().unwrap();
        assert!(types[0].pushed() && !types[0].polled());
        assert_eq!(
            described_event(&types[0]),
            "- incident.created (push, webhook): A new incident.\n  arguments: {\"type\":\"object\"}"
        );
    }

    #[test]
    fn polling_starts_from_now_then_follows_the_cursor_while_there_is_more() {
        let http = server(&[
            r#"{"jsonrpc":"2.0","id":2,"result":{"events":[{"eventId":"e1","name":"incident.created","timestamp":"t","data":{"id":1},"cursor":"c1"}],"cursor":"c1","hasMore":true}}"#,
            r#"{"jsonrpc":"2.0","id":3,"result":{"events":[],"cursor":"c2","truncated":true,"hasMore":false}}"#,
        ]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let listening = Listening {
            name: "incident.created",
            arguments: &arguments(),
            cursor: "",
            most: 5,
        };
        let heard = conn.heard(&listening, false).unwrap();
        assert_eq!(heard.cursor, "c2");
        assert!(heard.truncated);
        assert_eq!(
            heard.events[0].to_json(),
            r#"{"eventId":"e1","name":"incident.created","timestamp":"t","data":{"id":1}}"#
        );
        let calls = http.calls.lock().unwrap();
        assert!(calls[1].2.contains(r#""cursor":null"#) && calls[1].2.contains(r#""maxEvents":5"#));
        assert!(calls[2].2.contains(r#""cursor":"c1""#) && calls[2].2.contains(r#""maxEvents":4"#));
    }

    #[test]
    fn a_pushed_stream_is_read_until_its_first_heartbeat_and_keeps_the_last_cursor() {
        let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/active\",\"params\":{\"cursor\":\"c0\"}}\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/event\",\"params\":{\"eventId\":\"e7\",\"name\":\"incident.created\",\"data\":{\"id\":7},\"cursor\":\"c7\"}}\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/heartbeat\",\"params\":{\"cursor\":\"c8\"}}\n\n";
        let http = server(&[stream]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let listening = Listening {
            name: "incident.created",
            arguments: &arguments(),
            cursor: "c0",
            most: 5,
        };
        let heard = conn.heard(&listening, true).unwrap();
        assert_eq!((heard.events.len(), heard.cursor.as_str()), (1, "c8"));
        let calls = http.calls.lock().unwrap();
        assert!(calls[1].2.contains(r#""method":"events/stream""#));
        assert!(calls[1].2.contains(r#""heartbeatMs":5000"#));
        assert!(ended(stream, 5) && !ended("", 5));
    }

    #[test]
    fn a_stream_ended_by_the_server_before_any_event_is_an_error() {
        let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/terminated\",\"params\":{\"error\":{\"message\":\"access revoked\"}}}\n\n";
        let http = server(&[stream]);
        let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
        let listening = Listening {
            name: "incident.created",
            arguments: &arguments(),
            cursor: "",
            most: 5,
        };
        let error = conn.heard(&listening, true).unwrap_err();
        assert!(error.contains("access revoked"));
    }
}

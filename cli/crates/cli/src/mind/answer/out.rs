use httpd::Responder;
use json::Value;
use think::{Ending, Finish};

pub trait Out {
    fn id(&self) -> String;
    fn text(&mut self, text: &str) -> Result<(), String>;
    fn call(&mut self, call: Value) -> Result<(), String>;
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn stamp() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    format!("chatcmpl-{}", now.map_or(0, |since| since.as_nanos()))
}

fn reason(finish: &Finish, called: bool) -> &'static str {
    match (finish.ending, called) {
        (Ending::Length, _) => "length",
        (_, true) => "tool_calls",
        _ => "stop",
    }
}

fn usage(finish: &Finish) -> Value {
    let cached = object(vec![("cached_tokens", Value::Number(finish.cached as f64))]);
    object(vec![
        ("prompt_tokens", Value::Number(finish.prompt as f64)),
        ("completion_tokens", Value::Number(finish.produced as f64)),
        (
            "total_tokens",
            Value::Number((finish.prompt + finish.produced) as f64),
        ),
        ("prompt_tokens_details", cached),
    ])
}

#[derive(Default)]
pub struct Whole {
    id: String,
    said: String,
    calls: Vec<Value>,
}

impl Out for Whole {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn text(&mut self, text: &str) -> Result<(), String> {
        self.said.push_str(text);
        Ok(())
    }

    fn call(&mut self, call: Value) -> Result<(), String> {
        self.calls.push(call);
        Ok(())
    }
}

impl Whole {
    pub fn send(&self, responder: &mut Responder, finish: &Finish) -> Result<(), String> {
        let mut message = vec![("role", text("assistant")), ("content", text(&self.said))];
        if !self.calls.is_empty() {
            message.push(("tool_calls", Value::Array(self.calls.clone())));
        }
        let choice = object(vec![
            ("index", Value::Number(0.0)),
            ("message", object(message)),
            (
                "finish_reason",
                text(reason(finish, !self.calls.is_empty())),
            ),
        ]);
        let body = object(vec![
            ("id", text(&stamp())),
            ("object", text("chat.completion")),
            ("model", text(providers::local::MODEL)),
            ("choices", Value::Array(vec![choice])),
            ("usage", usage(finish)),
        ]);
        let json = ("Content-Type", "application/json");
        responder.send(200, &[json], body.to_json().as_bytes())
    }
}

pub struct Streamed<'a> {
    responder: &'a mut Responder,
    id: String,
    called: bool,
}

impl<'a> Streamed<'a> {
    pub fn begin(responder: &'a mut Responder) -> Result<Streamed<'a>, String> {
        let headers = [
            ("Content-Type", "text/event-stream"),
            ("Cache-Control", "no-cache"),
        ];
        responder.begin(200, &headers)?;
        Ok(Streamed {
            responder,
            id: stamp(),
            called: false,
        })
    }

    fn sent(&mut self, value: &Value) -> Result<(), String> {
        self.responder
            .chunk(format!("data: {}\n\n", value.to_json()).as_bytes())
    }

    fn delta(&mut self, delta: Value, finish: Value) -> Result<(), String> {
        let choice = object(vec![
            ("index", Value::Number(0.0)),
            ("delta", delta),
            ("finish_reason", finish),
        ]);
        let chunk = object(vec![
            ("id", text(&self.id)),
            ("object", text("chat.completion.chunk")),
            ("model", text(providers::local::MODEL)),
            ("choices", Value::Array(vec![choice])),
        ]);
        self.sent(&chunk)
    }

    pub fn end(mut self, finish: &Finish) -> Result<(), String> {
        let why = text(reason(finish, self.called));
        self.delta(object(Vec::new()), why)?;
        let last = object(vec![
            ("id", text(&self.id)),
            ("object", text("chat.completion.chunk")),
            ("choices", Value::Array(Vec::new())),
            ("usage", usage(finish)),
        ]);
        self.sent(&last)?;
        self.responder.chunk(b"data: [DONE]\n\n")?;
        self.responder.end()
    }

    pub fn fail(mut self, error: &str) -> Result<(), String> {
        let message = object(vec![
            ("message", text(error)),
            ("type", text("server_error")),
        ]);
        self.sent(&object(vec![("error", message)]))?;
        self.responder.end()
    }
}

impl Out for Streamed<'_> {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn text(&mut self, said: &str) -> Result<(), String> {
        if said.is_empty() {
            return Ok(());
        }
        self.delta(object(vec![("content", text(said))]), Value::Null)
    }

    fn call(&mut self, call: Value) -> Result<(), String> {
        self.called = true;
        self.delta(
            object(vec![("tool_calls", Value::Array(vec![call]))]),
            Value::Null,
        )
    }
}

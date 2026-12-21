use super::answer::{Shared, answer};
use super::files;
use super::worker::Worker;
use httpd::{Handler, Request, Responder, Server};
use json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use words::tr;

const WORKERS: usize = 4;

fn listed() -> String {
    let model = Value::Object(vec![
        (
            "id".to_string(),
            Value::String(providers::local::MODEL.to_string()),
        ),
        ("object".to_string(), Value::String("model".to_string())),
        ("owned_by".to_string(), Value::String("local".to_string())),
        (
            "context_length".to_string(),
            Value::Number(providers::local::WINDOW as f64),
        ),
    ]);
    Value::Object(vec![
        ("object".to_string(), Value::String("list".to_string())),
        ("data".to_string(), Value::Array(vec![model])),
    ])
    .to_json()
}

pub fn refused(responder: &mut Responder, status: u16, text: &str) -> Result<(), String> {
    let error = Value::Object(vec![(
        "error".to_string(),
        Value::Object(vec![
            ("message".to_string(), Value::String(text.to_string())),
            (
                "type".to_string(),
                Value::String("invalid_request_error".to_string()),
            ),
        ]),
    )]);
    let json = ("Content-Type", "application/json");
    responder.send(status, &[json], error.to_json().as_bytes())
}

fn routed(shared: &Shared, request: &Request, responder: &mut Responder) -> Result<(), String> {
    let path = request.path.trim_end_matches('/');
    match (request.method.as_str(), path) {
        ("GET", "/v1/models") => {
            let json = ("Content-Type", "application/json");
            responder.send(200, &[json], listed().as_bytes())
        }
        ("POST", "/v1/chat/completions") => answer(shared, request, responder),
        _ => refused(responder, 404, &tr!("nothing is served at {}", path)),
    }
}

pub fn serve(first: &Path, draft: Option<PathBuf>, address: &str) -> Result<Server, String> {
    let shared = Arc::new(Shared {
        worker: Worker::start(first.to_path_buf(), draft),
        path: first.to_path_buf(),
        tokens: OnceLock::new(),
    });
    let handler: Handler = Arc::new(move |request, responder| routed(&shared, request, responder));
    httpd::serve(address, WORKERS, handler)
}

pub fn address() -> String {
    format!("127.0.0.1:{}", providers::local::PORT)
}

pub fn begin(home: &Path) {
    if let Some(first) = files::first(home) {
        let _ = serve(&first, files::guesser(home), &address());
    }
}

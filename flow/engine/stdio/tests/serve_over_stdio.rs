use json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{ChildStdin, Command, Stdio};

const HELLO: &str = r#"{"id":1,"method":"hello","params":{"protocol":1}}"#;
const REGISTER: &str = r#"{"id":2,"method":"workflow.register","params":{"definitions":[{"name":"greet","version":1,"start":"hi","nodes":[{"id":"hi","kind":"step"}]}]}}"#;
const START: &str = r#"{"id":3,"method":"run.start","params":{"workflow":"greet","run":"r-1","input":{"name":"Ann"}}}"#;

fn said(input: &mut ChildStdin, line: &str) -> std::io::Result<()> {
    input.write_all(format!("{line}\n").as_bytes())
}

fn answer(id: f64, result: Value) -> String {
    Value::Object(vec![
        ("id".to_string(), Value::Number(id)),
        ("result".to_string(), result),
    ])
    .to_json()
}

fn served(method: &str, params: &Value, journal: &mut Vec<Value>) -> Option<Value> {
    match method {
        "journal.read" => Some(Value::Array(journal.clone())),
        "journal.append" => {
            let added = params.get("entries").and_then(Value::as_array)?;
            journal.extend(added.iter().cloned());
            Some(Value::Null)
        }
        "step.run" => json::parse(r#"{"output":{"greeting":"hello"}}"#).ok(),
        _ => None,
    }
}

#[test]
fn the_engine_registers_and_runs_a_workflow_over_its_standard_input_and_output() {
    let home = std::env::temp_dir().join(format!("engine-stdio-{}", std::process::id()));
    let mut engine = Command::new(env!("CARGO_BIN_EXE_engine"))
        .arg("--stdio")
        .env(sys::brand::variable("HOME"), &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = engine.stdin.take().unwrap();
    let mut lines = BufReader::new(engine.stdout.take().unwrap()).lines();
    let mut next = || json::parse(&lines.next().unwrap().unwrap()).unwrap();
    said(&mut input, HELLO).unwrap();
    let hello = next();
    let result = hello.get("result").unwrap();
    assert_eq!(result.get("protocol"), Some(&Value::Number(1.0)));
    let name = result.get("engine").and_then(|engine| engine.get("name"));
    assert_eq!(name.and_then(Value::as_str), Some(sys::brand::name()));
    said(&mut input, REGISTER).unwrap();
    assert!(next().get("result").is_some());
    said(&mut input, START).unwrap();
    let mut journal = Vec::new();
    let finished = loop {
        let message = next();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            break message;
        };
        let id = message.get("id").and_then(Value::as_f64).unwrap();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let result = served(method, &params, &mut journal).unwrap();
        said(&mut input, &answer(id, result)).unwrap();
    };
    drop(input);
    let outcome = finished
        .get("result")
        .and_then(|result| result.get("outcome"));
    let status = outcome.and_then(|outcome| outcome.get("status"));
    assert_eq!(
        status.and_then(Value::as_str),
        Some("completed"),
        "{finished:?}"
    );
    assert!(engine.wait().unwrap().success());
}

#[test]
fn the_engine_says_its_version_and_refuses_anything_else() {
    let version = Command::new(env!("CARGO_BIN_EXE_engine"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(version.status.success());
    let text = String::from_utf8(version.stdout).unwrap();
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
    let refused = Command::new(env!("CARGO_BIN_EXE_engine"))
        .arg("serve")
        .output()
        .unwrap();
    assert!(!refused.status.success());
    let told = String::from_utf8(refused.stderr).unwrap();
    assert!(told.contains("--stdio"), "{told}");
}

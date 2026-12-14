use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn the_program_answers_hello_over_its_standard_input_and_output() {
    let home = std::env::temp_dir().join(format!("serve-stdio-{}", std::process::id()));
    let mut engine = Command::new(env!("CARGO_BIN_EXE_program"))
        .args(["serve", "--stdio"])
        .env(remote::process::home_variable(), &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = engine.stdin.take().unwrap();
    let hello = "{\"id\":1,\"method\":\"hello\",\"params\":{\"protocol\":1,\"client\":{\"name\":\"test\",\"version\":\"1\"},\"listens\":[]}}\n";
    input.write_all(hello.as_bytes()).unwrap();
    let mut line = String::new();
    BufReader::new(engine.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    drop(input);
    let answer = json::parse(line.trim()).unwrap();
    let result = answer.get("result").unwrap();
    assert_eq!(result.get("protocol"), Some(&json::Value::Number(1.0)));
    let name = result.get("engine").and_then(|engine| engine.get("name"));
    assert_eq!(name.and_then(json::Value::as_str), Some(sys::brand::name()));
    assert!(engine.wait().unwrap().success());
}

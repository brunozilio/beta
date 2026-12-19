use super::*;

fn action(text: &str) -> Action {
    Action::read(&json::parse(text).unwrap(), "step").unwrap()
}

fn call<'a>(input: &'a Value, state: &'a Value, timeout_ms: Option<u64>) -> Call<'a> {
    Call {
        run: "r-1",
        node: "step",
        input,
        state,
        timeout_ms,
    }
}

fn place() -> Place<'static> {
    Place {
        program: "/bin/echo",
        folder: "/",
        trusted: false,
        sandbox: None,
    }
}

#[test]
fn a_command_reads_its_input_from_the_environment_never_from_its_text() {
    let input = json::parse(r#"{"name":"$(touch /tmp/never)"}"#).unwrap();
    let state = Value::Null;
    let line = format!("printf '%s' \"${}\"", variable("INPUT"));
    let step = action(&format!(r#"{{"run":{}}}"#, Value::String(line).to_json()));
    let said = run(&step, &place(), &call(&input, &state, None));
    let output = said.get("output").and_then(|output| output.get("output"));
    assert_eq!(
        output.and_then(Value::as_str),
        Some(input.to_json().as_str())
    );
}

#[test]
fn a_command_that_fails_or_runs_too_long_is_a_failure() {
    let (input, state) = (Value::Null, Value::Null);
    let failed = run(
        &action(r#"{"run":"echo no; exit 3"}"#),
        &place(),
        &call(&input, &state, None),
    );
    let message = failed
        .get("failure")
        .and_then(|failure| failure.get("message"));
    assert!(
        message
            .and_then(Value::as_str)
            .unwrap()
            .contains("ended with 3: no")
    );
    let slow = run(
        &action(r#"{"run":"sleep 5"}"#),
        &place(),
        &call(&input, &state, Some(200)),
    );
    let message = slow
        .get("failure")
        .and_then(|failure| failure.get("message"));
    assert!(
        message
            .and_then(Value::as_str)
            .unwrap()
            .contains("past its 200 ms")
    );
}

#[test]
fn an_agent_step_runs_the_program_in_print_mode_with_its_prompt_filled() {
    let input = Value::Null;
    let state = json::parse(r#"{"input":{"v":"1.2"},"steps":{},"signals":{}}"#).unwrap();
    let step = action(r#"{"agent":"reviewer","prompt":"Ship {{input.v}}","mode":"plan"}"#);
    let said = run(&step, &place(), &call(&input, &state, None));
    let text = said.get("output").and_then(|output| output.get("text"));
    assert_eq!(
        text.and_then(Value::as_str),
        Some("-p Ship 1.2 --permission-mode plan --agent reviewer")
    );
}

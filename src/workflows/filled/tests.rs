use super::*;

fn state() -> Value {
    json::parse(
        r#"{"input":{"args":"1.2","list":["a","b"]},"steps":{"test":{"status":0,"output":"ok"}},"signals":{}}"#,
    )
    .unwrap()
}

#[test]
fn a_path_of_the_state_is_written_in_place() {
    let said = filled(
        "Ship {{ input.args }} after {{steps.test.output}}",
        &state(),
    );
    assert_eq!(said, "Ship 1.2 after ok");
    assert_eq!(filled("{{input.list.1}}", &state()), "b");
}

#[test]
fn an_object_is_written_as_json() {
    let said = filled("{{steps.test}}", &state());
    assert!(said.contains("\"status\": 0"));
}

#[test]
fn an_unknown_path_or_an_open_brace_stays_as_written() {
    assert_eq!(filled("{{steps.ship}}", &state()), "{{steps.ship}}");
    assert_eq!(filled("{{env.HOME}}", &state()), "{{env.HOME}}");
    assert_eq!(filled("left {{ open", &state()), "left {{ open");
}

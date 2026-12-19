use super::{Hello, Listen};
use json::parse;

fn hello(text: &str) -> Result<Hello, String> {
    Hello::take(&parse(text).unwrap())
}

#[test]
fn listens_take_a_bare_event_or_one_kept_to_some_steps() {
    let said = hello(r#"{"protocol":1,"listens":["RunEnd",{"event":"PreStep","steps":["pay"]}]}"#);
    let listens = said.unwrap().listens;
    assert_eq!(
        listens,
        [
            Listen {
                event: "RunEnd".to_string(),
                steps: None
            },
            Listen {
                event: "PreStep".to_string(),
                steps: Some(vec!["pay".to_string()])
            }
        ]
    );
}

#[test]
fn an_event_the_engine_never_fires_or_one_named_twice_is_refused() {
    let unknown = hello(r#"{"protocol":1,"listens":["Whenever"]}"#).unwrap_err();
    assert!(unknown.contains("never fires"), "{unknown}");
    let twice = hello(r#"{"protocol":1,"listens":["RunEnd","RunEnd"]}"#).unwrap_err();
    assert!(twice.contains("twice"), "{twice}");
}

#[test]
fn breakers_and_telemetry_are_read_strictly() {
    let said =
        hello(r#"{"protocol":1,"breakers":true,"telemetry":{"endpoint":"http://localhost:4318"}}"#);
    let said = said.unwrap();
    assert!(said.breakers);
    assert_eq!(said.telemetry.unwrap().endpoint, "http://localhost:4318");
    let header =
        hello(r#"{"protocol":1,"telemetry":{"endpoint":"https://a.b","headers":{"x":1}}}"#);
    assert!(header.unwrap_err().contains("headers.x"));
    let extra = hello(r#"{"protocol":1,"client":"me"}"#).unwrap_err();
    assert!(extra.contains("unknown field"), "{extra}");
}

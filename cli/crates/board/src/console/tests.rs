use super::{Console, Place};
use crate::store::Listeners;
use crate::testing::{Scratch, parsed, programs};
use std::path::Path;
use std::time::Duration;

#[test]
fn the_console_learns_the_commands_and_tells_only_its_own_card() {
    let data = Scratch::new("console");
    let listeners = Listeners::default();
    let events = listeners.listen();
    let place = Place {
        folder: &data.0.join("console"),
        workspace: &data.0,
        program: Path::new("/bin/false"),
        wrapped: ("console", None),
    };
    let (console, _writer) = Console::open(&place, programs(), listeners).unwrap();
    assert_eq!(console.menu().to_json(), r#"{"entries":[],"arguments":{}}"#);
    let menu = parsed(r#"{"type":"menu","entries":[{"name":"model"}],"arguments":3}"#);
    let told = console.learn(&menu).unwrap();
    let kept = r#"{"entries":[{"name":"model"}],"arguments":{}}"#;
    assert_eq!(told.to_json(), format!(r#"{{"menu":{kept}}}"#));
    assert_eq!(console.menu().to_json(), kept);
    let listed = r#"{"type":"menu","entries":[],"arguments":{"model":[{"name":"a:one"}]}}"#;
    console.learn(&parsed(listed));
    console.learn(&parsed(
        r#"{"type":"menu","entries":[],"arguments":{"model":[]}}"#,
    ));
    assert_eq!(console.models(), ["a:one"]);
    assert!(console.described().is_empty());
    let about = r#"{"type":"menu","entries":[],"arguments":{"model":[{"name":"a:one","description":"Fast"},{"name":"b:two","description":""}]}}"#;
    console.learn(&parsed(about));
    assert_eq!(
        console.described(),
        [("a:one".to_string(), "Fast".to_string())]
    );
    let told = super::described(vec![
        ("a:one".to_string(), "Fast".to_string()),
        ("a:one".to_string(), "Other".to_string()),
    ]);
    assert_eq!(told.to_json(), r#"{"a:one":"Fast"}"#);
    let card = console.card("high");
    assert!(card.is("effort", "high") && card.is("worktree", &data.text()));
    let event = events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(event.get("console").is_some());
}

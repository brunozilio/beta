use crate::print::testing::{kind, talking};
use commands::{Console, Entry, Meter, Tone};
use json::Value;

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or("")
}

#[test]
fn a_turn_takes_an_index_with_a_step_and_steps_only_rows_that_turn() {
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"value":{"index":0,"delta":-1}}"#,
        r#"{"type":"console","id":2,"value":1}"#,
        r#"{"type":"console","id":3,"value":{"index":1,"delta":1}}"#,
    ]);
    let turns = [true, false];
    let asked = || printer.turn("Settings", &["Language", "Back"], &turns);
    assert_eq!(asked(), Ok(Some((0, -1))));
    assert_eq!(asked(), Ok(Some((1, 0))));
    assert_eq!(asked(), Ok(None));
    let first = &sink.events()[0];
    assert_eq!(field(first, "kind"), "turn");
    assert_eq!(
        first.get("turns").unwrap().to_json(),
        "[true,false]".to_string()
    );
}

#[test]
fn text_and_secret_take_a_string_and_nothing_else() {
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"value":"ana"}"#,
        r#"{"type":"console","id":2,"value":3}"#,
    ]);
    assert_eq!(printer.text("Name"), Ok(Some("ana".to_string())));
    assert_eq!(printer.secret("Token"), Ok(None));
    let kinds: Vec<String> = sink
        .events()
        .iter()
        .map(|each| field(each, "kind").to_string())
        .collect();
    assert_eq!(kinds, ["text", "secret"]);
}

#[test]
fn tabs_slide_and_fields_are_dialogs_of_their_own() {
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"closed":true}"#,
        r#"{"type":"console","id":2,"value":2}"#,
        r#"{"type":"console","id":3,"value":0}"#,
    ]);
    let tabs = vec![("Status".to_string(), vec!["ok".to_string()])];
    assert_eq!(printer.tabs(Vec::new(), 0), Ok(false));
    assert_eq!(printer.tabs(tabs, 0), Ok(true));
    assert_eq!(
        printer.slide("Effort", &["low", "mid", "high"], 1),
        Ok(Some(2))
    );
    let fields = [("Address", "https://x".to_string())];
    assert_eq!(
        printer.fields("Jira", &fields, &["Disconnect"]),
        Ok(Some(0))
    );
    let events = sink.events();
    assert_eq!(
        events[0].to_json(),
        r#"{"type":"dialog","id":1,"kind":"tabs","tabs":[{"title":"Status","lines":["ok"]}],"opened":0}"#
    );
    assert_eq!(field(&events[1], "kind"), "slide");
    assert_eq!(
        events[2].get("fields").unwrap().to_json(),
        r#"[["Address","https://x"]]"#
    );
}

#[test]
fn menus_mentions_and_plain_events_are_written_as_lines() {
    let (printer, sink, _) = talking(&[]);
    let models = vec![("model".to_string(), vec![Entry::new("small", "")])];
    printer.menu(vec![Entry::new("usage", "shows usage")], models);
    printer.mentions(vec![Entry::new("explore", "reads")], Vec::new());
    printer.notice("n").unwrap();
    printer.brief("b").unwrap();
    printer.print("p").unwrap();
    printer.suggest("next").unwrap();
    printer.moved(3).unwrap();
    printer.reveal("/work/.agents/memory").unwrap();
    printer.working(&mut || {}).unwrap();
    let events = sink.events();
    assert_eq!(
        events[0].to_json(),
        r#"{"type":"menu","entries":[{"name":"usage","description":"shows usage"}],"arguments":{"model":[{"name":"small","description":""}]}}"#
    );
    assert_eq!(
        events[1].to_json(),
        r#"{"type":"mentions","agents":[{"name":"explore","description":"reads"}],"skills":[]}"#
    );
    let kinds: Vec<&str> = events[2..].iter().map(kind).collect();
    assert_eq!(
        kinds,
        [
            "notice", "brief", "print", "suggest", "moved", "reveal", "busy", "busy"
        ]
    );
    assert_eq!(field(&events[6], "mode"), "bypass");
    assert_eq!(field(&events[7], "folder"), "/work/.agents/memory");
}

#[test]
fn loading_is_busy_with_its_title_around_the_work() {
    let (printer, sink, _) = talking(&[]);
    let mut ran = false;
    printer
        .loading("Models", "Listing", &mut || ran = true)
        .unwrap();
    assert!(ran);
    let events = sink.events();
    assert_eq!(
        events[0].to_json(),
        r#"{"type":"busy","on":true,"title":"Models","text":"Listing"}"#
    );
    assert_eq!(events[1].to_json(), r#"{"type":"busy","on":false}"#);
}

#[test]
fn tones_and_the_gauge_are_plain_text() {
    let (printer, _, _) = talking(&[]);
    assert_eq!(printer.tone(Tone::Accent, "hi"), "hi");
    let meter = Meter {
        title: "model".to_string(),
        window: 1000,
        buffer: 100,
        slices: vec![("System".to_string(), 300)],
    };
    let lines = printer.gauge(&meter);
    assert!(lines.iter().any(|line| line.contains("System")));
    assert!(lines.iter().all(|line| !line.contains('\u{1b}')));
    assert!(printer.pictures().is_empty());
}

use super::{BYPASS, World, all_ok, played};
use sdk::ports::Files;

const CONFIG: &str = "/home/config.json";

fn collected(world: &World) -> Vec<(String, String)> {
    let calls = world.collector.calls.lock().unwrap();
    calls
        .iter()
        .map(|(url, _, body)| (url.clone(), body.clone()))
        .collect()
}

#[test]
fn without_telemetry_in_the_configuration_nothing_is_sent() {
    let world = World::default();
    all_ok(&played(&world, BYPASS, &["demo edit"]));
    assert!(collected(&world).is_empty());
}

#[test]
fn a_message_is_exported_as_gen_ai_spans_without_any_prompt_arguments_or_output() {
    let world = World::default();
    let config =
        r#"{"telemetry":{"endpoint":"http://localhost:4318","attributes":{"team":"payments"}}}"#;
    world.disk.write(CONFIG, config).unwrap();
    world.collector.says(200, "{}", &[]);
    all_ok(&played(&world, BYPASS, &["demo edit"]));
    let sent = collected(&world);
    assert_eq!(sent.len(), 1);
    let (url, body) = &sent[0];
    assert_eq!(url, "http://localhost:4318/v1/traces");
    for expected in [
        "invoke_agent main",
        "execute_tool write_file",
        "execute_tool edit_file",
        "\"gen_ai.operation.name\",\"value\":{\"stringValue\":\"chat\"}",
        "gen_ai.usage.output_tokens",
        "payments",
    ] {
        assert!(body.contains(expected), "{expected} is missing from {body}");
    }
    for private in [
        "demo edit",
        "first line",
        "notes.md",
        "Done: the file",
        "I will create",
    ] {
        assert!(!body.contains(private), "{private} leaked into {body}");
    }
    assert!(world.disk.read(CONFIG).unwrap().contains("localhost:4318"));
}

#[test]
fn a_collector_that_cannot_be_reached_leaves_one_note_and_the_answer_stands() {
    let world = World::default();
    let config = r#"{"telemetry":{"endpoint":"http://localhost:4318"}}"#;
    world.disk.write(CONFIG, config).unwrap();
    all_ok(&played(&world, BYPASS, &["demo edit"]));
    let shown = world.sink.text();
    assert!(shown.contains("Done: the file was created"), "{shown}");
    assert_eq!(
        shown.matches("Telemetry was not sent").count(),
        1,
        "{shown}"
    );
}

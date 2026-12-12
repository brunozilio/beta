use super::super::tests::DISCOVERED;
use super::*;
use testkit::ScriptedHttp;

fn server(answers: &[&str]) -> ScriptedHttp {
    let http = ScriptedHttp::default();
    let offered = DISCOVERED.replace(
        r#""io.modelcontextprotocol/tasks":{}"#,
        r#""io.modelcontextprotocol/events":{"listChanged":true}"#,
    );
    http.says(200, &offered, &[]);
    for body in answers {
        http.says(200, body, &[]);
    }
    http
}

fn arguments() -> Value {
    json::parse(r#"{"severity":"P1"}"#).unwrap()
}

#[test]
fn event_types_say_how_they_are_delivered_and_what_they_take() {
    let http = server(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"events":[{"name":"incident.created","description":"A new incident.","delivery":["push","webhook"],"inputSchema":{"type":"object"}}]}}"#,
    ]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let types = conn.event_types().unwrap();
    assert!(types[0].pushed() && !types[0].polled());
    assert_eq!(
        described_event(&types[0]),
        "- incident.created (push, webhook): A new incident.\n  arguments: {\"type\":\"object\"}"
    );
}

#[test]
fn polling_starts_from_now_then_follows_the_cursor_while_there_is_more() {
    let http = server(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"events":[{"eventId":"e1","name":"incident.created","timestamp":"t","data":{"id":1},"cursor":"c1"}],"cursor":"c1","hasMore":true}}"#,
        r#"{"jsonrpc":"2.0","id":3,"result":{"events":[],"cursor":"c2","truncated":true,"hasMore":false}}"#,
    ]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let listening = Listening {
        name: "incident.created",
        arguments: &arguments(),
        cursor: "",
        most: 5,
    };
    let heard = conn.heard(&listening, false).unwrap();
    assert_eq!(heard.cursor, "c2");
    assert!(heard.truncated);
    assert_eq!(
        heard.events[0].to_json(),
        r#"{"eventId":"e1","name":"incident.created","timestamp":"t","data":{"id":1}}"#
    );
    let calls = http.calls.lock().unwrap();
    assert!(calls[1].2.contains(r#""cursor":null"#) && calls[1].2.contains(r#""maxEvents":5"#));
    assert!(calls[2].2.contains(r#""cursor":"c1""#) && calls[2].2.contains(r#""maxEvents":4"#));
}

#[test]
fn a_pushed_stream_is_read_until_its_first_heartbeat_and_keeps_the_last_cursor() {
    let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/active\",\"params\":{\"cursor\":\"c0\"}}\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/event\",\"params\":{\"eventId\":\"e7\",\"name\":\"incident.created\",\"data\":{\"id\":7},\"cursor\":\"c7\"}}\n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/heartbeat\",\"params\":{\"cursor\":\"c8\"}}\n\n";
    let http = server(&[stream]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let listening = Listening {
        name: "incident.created",
        arguments: &arguments(),
        cursor: "c0",
        most: 5,
    };
    let heard = conn.heard(&listening, true).unwrap();
    assert_eq!((heard.events.len(), heard.cursor.as_str()), (1, "c8"));
    let calls = http.calls.lock().unwrap();
    assert!(calls[1].2.contains(r#""method":"events/stream""#));
    assert!(calls[1].2.contains(r#""heartbeatMs":5000"#));
    assert!(ended(stream, 5) && !ended("", 5));
}

#[test]
fn a_stream_ended_by_the_server_before_any_event_is_an_error() {
    let stream = "data: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/events/terminated\",\"params\":{\"error\":{\"message\":\"access revoked\"}}}\n\n";
    let http = server(&[stream]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let listening = Listening {
        name: "incident.created",
        arguments: &arguments(),
        cursor: "",
        most: 5,
    };
    let error = conn.heard(&listening, true).unwrap_err();
    assert!(error.contains("access revoked"));
}

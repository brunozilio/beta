use super::*;
use sdk::{Answer, Front, Question, Show};
use std::sync::Mutex;
use testkit::{Fixed, ScriptedHttp};

pub const DISCOVERED: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"resultType":"complete","supportedVersions":["2026-07-28"],"capabilities":{"tools":{},"extensions":{"io.modelcontextprotocol/tasks":{}}}}}"#;
const READY: &str = r#"{"jsonrpc":"2.0","id":2,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}}}}"#;
const NOT_FOUND: &str =
    r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#;

pub struct Answering {
    pub picks: Option<Vec<Vec<String>>>,
    pub attended: bool,
    pub stopped: bool,
    pub asked: Mutex<Vec<(String, Vec<String>)>>,
}

impl Front for Answering {
    fn show(&self, _event: &Show) {}

    fn approve(&self, _request: &sdk::front::Request) -> Answer {
        Answer::No
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let mut asked = self.asked.lock().unwrap();
        for each in questions {
            let labels = each.choices.iter().map(|(label, _)| label.clone());
            asked.push((each.text.to_string(), labels.collect()));
        }
        self.picks.clone()
    }

    fn cancelled(&self) -> bool {
        self.stopped
    }

    fn attended(&self) -> bool {
        self.attended
    }
}

pub fn answering(picks: Option<&[&[&str]]>) -> Answering {
    let row = |each: &&[&str]| each.iter().map(|pick| pick.to_string()).collect();
    Answering {
        picks: picks.map(|all| all.iter().map(row).collect()),
        attended: true,
        stopped: false,
        asked: Mutex::new(Vec::new()),
    }
}

pub fn modern(answers: &[&str]) -> ScriptedHttp {
    let http = ScriptedHttp::default();
    http.says(200, DISCOVERED, &[]);
    for body in answers {
        http.says(200, body, &[]);
    }
    http
}

fn legacy(answers: &[(u16, &str)]) -> ScriptedHttp {
    let http = ScriptedHttp::default();
    http.says(404, NOT_FOUND, &[]);
    http.says(200, READY, &[("Mcp-Session-Id", "s-1")]);
    http.says(202, "", &[]);
    for (status, body) in answers {
        http.says(*status, body, &[]);
    }
    http
}

fn header<'a>(sent: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let found = sent.iter().find(|(key, _)| key.eq_ignore_ascii_case(name));
    found.map(|(_, value)| value.as_str())
}

fn person(front: &Answering) -> Person<'_> {
    Person {
        front,
        clock: &Fixed,
        who: "docs",
    }
}

#[test]
fn a_modern_server_is_found_with_discover_and_every_request_says_who_asks_and_for_what() {
    let http =
        modern(&[r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"complete","tools":[]}}"#]);
    let token = vec![("Authorization".to_string(), "Bearer t".to_string())];
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &token).unwrap();
    assert!(conn.modern() && conn.offers(TASKS) && !conn.offers(EVENTS));
    assert!(conn.tools().unwrap().is_empty());
    let calls = http.calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(calls[0].2.contains(r#""method":"server/discover""#));
    for call in calls.iter() {
        assert!(
            call.2
                .contains(r#""io.modelcontextprotocol/protocolVersion":"2026-07-28""#)
        );
        assert!(call.2.contains(r#""elicitation":{"form":{},"url":{}}"#));
        assert_eq!(header(&call.1, "MCP-Protocol-Version"), Some(MODERN));
        assert!(call.1.contains(&token[0]));
        assert_eq!(header(&call.1, SESSION), None);
    }
    assert_eq!(header(&calls[1].1, "Mcp-Method"), Some("tools/list"));
}

#[test]
fn an_older_server_is_met_with_initialize_and_keeps_its_session_and_version_after() {
    let http = legacy(&[(200, r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[]}}"#)]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    assert!(!conn.modern());
    conn.tools().unwrap();
    let calls = http.calls.lock().unwrap();
    assert!(calls[1].2.contains(r#""method":"initialize""#));
    assert!(calls[1].2.contains(r#""protocolVersion":"2025-11-25""#));
    assert!(calls[1].2.contains(r#""io.modelcontextprotocol/tasks":{}"#));
    assert!(!calls[1].2.contains("_meta") && !calls[1].2.contains("elicitation"));
    assert_eq!(header(&calls[1].1, "MCP-Protocol-Version"), None);
    assert!(calls[2].2.contains("notifications/initialized"));
    for call in &calls[2..] {
        assert_eq!(header(&call.1, SESSION), Some("s-1"));
        assert_eq!(header(&call.1, "MCP-Protocol-Version"), Some("2025-06-18"));
        assert_eq!(header(&call.1, "Mcp-Method"), None);
    }
}

#[test]
fn a_server_that_answers_discover_with_a_bare_400_is_an_older_one_too() {
    let http = ScriptedHttp::default();
    http.says(400, "Bad Request: No valid session ID provided", &[]);
    http.says(200, READY, &[]);
    http.says(202, "", &[]);
    assert!(
        !Conn::open(&http, "https://mcp.test/mcp", &[])
            .unwrap()
            .modern()
    );
}

#[test]
fn tools_are_read_page_by_page_and_described_with_their_arguments() {
    let first = r#"{"jsonrpc":"2.0","id":3,"result":{"tools":[{"name":"get_issue","description":"Read an issue.\nMore.","inputSchema":{"type":"object"}}],"nextCursor":"c2"}}"#;
    let second = r#"{"jsonrpc":"2.0","id":4,"result":{"tools":[{"name":"search"}]}}"#;
    let http = legacy(&[(200, first), (200, second)]);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let tools = conn.tools().unwrap();
    assert_eq!(tools.len(), 2);
    assert_eq!(
        described(&tools[0]),
        "- get_issue: Read an issue.\n  arguments: {\"type\":\"object\"}"
    );
    assert!(http.calls.lock().unwrap()[4].2.contains(r#""cursor":"c2""#));
}

#[test]
fn a_call_returns_the_text_from_an_event_stream_and_an_error_result_is_an_error() {
    let stream = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"ABC-1: fix\"},{\"type\":\"image\"}]}}\n\n";
    let failed = r#"{"jsonrpc":"2.0","id":3,"result":{"isError":true,"content":[{"type":"text","text":"no such issue"}]}}"#;
    let http = modern(&[stream, failed]);
    let front = answering(None);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let args = json::parse(r#"{"key":"ABC-1"}"#).unwrap();
    let out = conn
        .call("get_issue", args.clone(), &person(&front))
        .unwrap();
    assert_eq!(out, "ABC-1: fix\n[image content left out]");
    let refused = conn.call("get_issue", args, &person(&front)).unwrap_err();
    assert_eq!(refused, "no such issue");
    let calls = http.calls.lock().unwrap();
    assert!(calls[1].2.contains(r#""arguments":{"key":"ABC-1"}"#));
    assert_eq!(header(&calls[1].1, "Mcp-Name"), Some("get_issue"));
}

#[test]
fn refusals_say_what_to_check() {
    let http = ScriptedHttp::default();
    http.says(401, "", &[]);
    let denied = Conn::open(&http, "https://mcp.test/mcp", &[])
        .err()
        .unwrap();
    assert!(denied.contains("token variable"));
    let http = ScriptedHttp::default();
    http.says(200, "<html>hello</html>", &[]);
    let page = Conn::open(&http, "https://mcp.test/mcp", &[])
        .err()
        .unwrap();
    assert!(page.contains("sent no answer"));
    let http = ScriptedHttp::default();
    http.says(
        400,
        r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32022,"message":"Unsupported protocol version"}}"#,
        &[],
    );
    let modern_only = Conn::open(&http, "https://mcp.test/mcp", &[])
        .err()
        .unwrap();
    assert!(modern_only.contains("Unsupported protocol version"));
    let http = modern(&[r#"{"jsonrpc":"2.0","id":2,"error":{"message":"unknown tool"}}"#]);
    let front = answering(None);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let unknown = conn.call("nope", Value::Null, &person(&front)).unwrap_err();
    assert!(unknown.contains("unknown tool"));
}

#[test]
fn a_refusal_for_missing_scopes_is_kept_so_the_next_sign_in_asks_for_them() {
    let http = modern(&[]);
    http.says(
        403,
        "",
        &[(
            "WWW-Authenticate",
            r#"Bearer error="insufficient_scope", scope="files:write""#,
        )],
    );
    let front = answering(None);
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let error = conn
        .call("write", Value::Null, &person(&front))
        .unwrap_err();
    assert!(error.contains("files:write") && error.contains("/tools"));
    assert_eq!(conn.challenge().unwrap().scope, ["files:write"]);
}

#[test]
fn a_name_that_is_not_plain_ascii_is_sent_in_base64() {
    let params = json::parse(r#"{"name":"café"}"#).unwrap();
    assert_eq!(named_by("tools/call", &params), "=?base64?Y2Fmw6k=?=");
    assert_eq!(named_by("tools/list", &params), "");
}

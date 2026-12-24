use crate::board::tests::{asked, board, entered, site_with};
use httpd::Server;
use json::Value;

const CALL: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_tasks"}}"#;

fn posted(server: &Server, path: &str, (origin, cookie): (&str, &str), body: &str) -> String {
    let head = format!("POST {path} HTTP/1.1\r\nOrigin: {origin}\r\nCookie: {cookie}");
    asked(server, &head, body)
}

fn told(answer: &str) -> Value {
    json::parse(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
}

fn text(value: &Value, name: &str) -> String {
    let found = value.get(name).and_then(Value::as_str);
    found.unwrap_or("").to_string()
}

fn mcp(server: &Server, key: &str) -> String {
    let head = format!("POST /mcp HTTP/1.1\r\nAuthorization: Bearer {key}");
    asked(server, &head, CALL)
}

#[test]
fn a_key_is_shown_once_calls_the_tools_and_ends_when_it_is_deleted() {
    let server = site_with(Some(board()), None);
    let cookie = entered(&server, "bia");
    let own = ("http://localhost", cookie.as_str());
    let made = told(&posted(&server, "/api/keys", own, r#"{"name":"Robot"}"#));
    let key = text(&made, "key");
    assert_eq!(key.len(), 64);
    assert!(mcp(&server, &key).contains("list_tasks by Robot"));
    let head = format!("GET /api/keys HTTP/1.1\r\nCookie: {cookie}");
    let listed = asked(&server, &head, "");
    assert!(listed.contains("Robot") && !listed.contains(&key));
    let head = format!("GET /api/oauth/links HTTP/1.1\r\nCookie: {cookie}");
    assert!(!asked(&server, &head, "").contains("Robot"));
    let id = text(
        &told(&listed).get("keys").unwrap().as_array().unwrap()[0],
        "id",
    );
    posted(
        &server,
        "/api/keys/end",
        own,
        &format!(r#"{{"id":"{id}"}}"#),
    );
    assert!(mcp(&server, &key).starts_with("HTTP/1.1 401"));
    server.stop();
}

#[test]
fn a_key_opens_no_page_and_is_made_only_from_the_site_by_someone_inside() {
    let server = site_with(Some(board()), None);
    let cookie = entered(&server, "ana");
    let given = r#"{"name":"Robot"}"#;
    let foreign = posted(&server, "/api/keys", ("http://evil.test", &cookie), given);
    assert!(foreign.starts_with("HTTP/1.1 401") || foreign.starts_with("HTTP/1.1 403"));
    let outside = posted(&server, "/api/keys", ("http://localhost", ""), given);
    assert!(outside.starts_with("HTTP/1.1 401"));
    let nameless = posted(
        &server,
        "/api/keys",
        ("http://localhost", &cookie),
        r#"{"name":" "}"#,
    );
    assert!(nameless.starts_with("HTTP/1.1 400"));
    let made = told(&posted(
        &server,
        "/api/keys",
        ("http://localhost", &cookie),
        given,
    ));
    let site = format!(
        "GET /api/state HTTP/1.1\r\nCookie: entry={}",
        text(&made, "key")
    );
    assert!(asked(&server, &site, "").starts_with("HTTP/1.1 401"));
    server.stop();
}

#[test]
fn a_person_keeps_twenty_keys_at_most() {
    let server = site_with(Some(board()), None);
    let cookie = entered(&server, "ana");
    let make = || {
        posted(
            &server,
            "/api/keys",
            ("http://localhost", &cookie),
            r#"{"name":"K"}"#,
        )
    };
    for _ in 0..super::MOST {
        assert!(make().starts_with("HTTP/1.1 200"));
    }
    assert!(make().starts_with("HTTP/1.1 409"));
    server.stop();
}

use super::challenge;
use crate::board::tests::{asked, board, entered, site_with};
use httpd::Server;
use json::Value;

const VERIFIER: &str = "a-verifier-that-only-the-client-knows-0123456789";
const REDIRECT: &str = "http%3A%2F%2Flocalhost%3A5%2Fcb";

fn body(answer: &str) -> Value {
    json::parse(answer.split_once("\r\n\r\n").unwrap().1).unwrap()
}

fn text(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn posted(server: &Server, path: &str, given: &str) -> String {
    asked(server, &format!("POST {path} HTTP/1.1"), given)
}

fn registered(server: &Server) -> String {
    let given = r#"{"client_name":"Claude","redirect_uris":["http://localhost:5/cb"]}"#;
    text(
        &body(&posted(server, "/oauth/register", given)),
        "client_id",
    )
}

fn query(client: &str) -> String {
    let proof = challenge(VERIFIER);
    format!(
        "response_type=code&client_id={client}&redirect_uri={REDIRECT}&state=s1&code_challenge={proof}&code_challenge_method=S256&resource=http%3A%2F%2Flocalhost%2Fmcp"
    )
}

fn approved(server: &Server, cookie: &str, (client, scopes): (&str, &str)) -> String {
    let head =
        format!("POST /api/oauth/approve HTTP/1.1\r\nOrigin: http://localhost\r\nCookie: {cookie}");
    let given = format!(
        r#"{{"query":"{}","scopes":"{scopes}","squad":""}}"#,
        query(client)
    );
    asked(server, &head, &given)
}

fn code(answer: &str) -> String {
    let to = text(&body(answer), "to");
    assert!(to.starts_with("http://localhost:5/cb?code="), "{to}");
    assert!(to.contains("&state=s1&iss=http%3A%2F%2Flocalhost"), "{to}");
    let rest = to.split("code=").nth(1).unwrap();
    rest.split('&').next().unwrap().to_string()
}

fn exchange(server: &Server, client: &str, (code, verifier): (&str, &str)) -> String {
    let form = format!(
        "grant_type=authorization_code&client_id={client}&redirect_uri={REDIRECT}&code={code}&code_verifier={verifier}"
    );
    posted(server, "/oauth/token", &form)
}

fn mcp(server: &Server, token: &str, message: &str) -> String {
    let head = format!("POST /mcp HTTP/1.1\r\nAuthorization: Bearer {token}");
    asked(server, &head, message)
}

const CALL: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_tasks"}}"#;

#[test]
fn a_client_finds_the_sign_in_connects_with_a_person_s_approval_and_calls_a_tool() {
    let server = site_with(Some(board()), None);
    let refused = mcp(&server, "", CALL);
    assert!(refused.starts_with("HTTP/1.1 401"));
    assert!(refused.contains(
        r#"resource_metadata="http://localhost/.well-known/oauth-protected-resource/mcp""#
    ));
    let told = body(&asked(
        &server,
        "GET /.well-known/oauth-authorization-server HTTP/1.1",
        "",
    ));
    assert_eq!(text(&told, "issuer"), "http://localhost");
    let (client, cookie) = (registered(&server), entered(&server, "bia"));
    let head = format!(
        "GET /api/oauth/ask?{} HTTP/1.1\r\nCookie: {cookie}",
        query(&client)
    );
    let asks = asked(&server, &head, "");
    assert!(
        asks.contains(r#""client":"Claude""#) && !asks.contains("manage"),
        "{asks}"
    );
    let code = code(&approved(&server, &cookie, (&client, "see work manage")));
    let tokens = body(&exchange(&server, &client, (&code, VERIFIER)));
    assert_eq!(text(&tokens, "scope"), "see work offline_access");
    let access = text(&tokens, "access_token");
    assert!(mcp(&server, &access, CALL).contains("list_tasks by Claude"));
    let site = format!("GET /api/state HTTP/1.1\r\nCookie: entry={access}");
    assert!(asked(&server, &site, "").starts_with("HTTP/1.1 401"));
    assert!(mcp(&server, &text(&tokens, "refresh_token"), CALL).starts_with("HTTP/1.1 401"));
    assert!(mcp(&server, cookie.trim_start_matches("entry="), CALL).starts_with("HTTP/1.1 401"));
    server.stop();
}

#[test]
fn a_code_works_once_and_only_with_its_proof() {
    let server = site_with(Some(board()), None);
    let (client, cookie) = (registered(&server), entered(&server, "ana"));
    let stolen = code(&approved(&server, &cookie, (&client, "see")));
    assert!(exchange(&server, &client, (&stolen, "guess")).starts_with("HTTP/1.1 400"));
    assert!(exchange(&server, &client, (&stolen, VERIFIER)).starts_with("HTTP/1.1 400"));
    let code = code(&approved(&server, &cookie, (&client, "see")));
    assert!(exchange(&server, &client, (&code, VERIFIER)).starts_with("HTTP/1.1 200"));
    assert!(exchange(&server, &client, (&code, VERIFIER)).starts_with("HTTP/1.1 400"));
    server.stop();
}

#[test]
fn a_connection_is_renewed_once_per_token_and_ends_when_the_person_disconnects_it() {
    let server = site_with(Some(board()), None);
    let (client, cookie) = (registered(&server), entered(&server, "ana"));
    let code = code(&approved(&server, &cookie, (&client, "see")));
    let first = body(&exchange(&server, &client, (&code, VERIFIER)));
    let renew = |token: &str| {
        let form = format!("grant_type=refresh_token&client_id={client}&refresh_token={token}");
        posted(&server, "/oauth/token", &form)
    };
    let second = body(&renew(&text(&first, "refresh_token")));
    assert!(renew(&text(&first, "refresh_token")).starts_with("HTTP/1.1 400"));
    let access = text(&second, "access_token");
    assert!(mcp(&server, &access, CALL).starts_with("HTTP/1.1 200"));
    let head = format!("GET /api/oauth/links HTTP/1.1\r\nCookie: {cookie}");
    let links = body(&asked(&server, &head, ""));
    let links = links.get("links").and_then(Value::as_array).unwrap();
    assert_eq!(links.len(), 1);
    let head =
        format!("POST /api/oauth/unlink HTTP/1.1\r\nOrigin: http://localhost\r\nCookie: {cookie}");
    asked(
        &server,
        &head,
        &format!(r#"{{"id":"{}"}}"#, text(&links[0], "id")),
    );
    assert!(mcp(&server, &access, CALL).starts_with("HTTP/1.1 401"));
    assert!(renew(&text(&second, "refresh_token")).starts_with("HTTP/1.1 400"));
    server.stop();
}

#[test]
fn nobody_approves_from_another_page_or_without_choosing_anything() {
    let server = site_with(Some(board()), None);
    let (client, cookie) = (registered(&server), entered(&server, "ana"));
    let given = format!(r#"{{"query":"{}","scopes":"see"}}"#, query(&client));
    let head =
        format!("POST /api/oauth/approve HTTP/1.1\r\nOrigin: http://evil.test\r\nCookie: {cookie}");
    assert!(asked(&server, &head, &given).starts_with("HTTP/1.1 403"));
    assert!(approved(&server, &cookie, (&client, "")).starts_with("HTTP/1.1 400"));
    assert!(approved(&server, "", (&client, "see")).starts_with("HTTP/1.1 401"));
    server.stop();
}

#[test]
fn a_terminal_signs_in_the_same_way_and_only_from_its_own_computer() {
    let server = site_with(Some(board()), None);
    let (client, cookie) = (registered(&server), entered(&server, "bia"));
    let ask = |client: &str, redirect: &str| {
        let wanted = query(client).replace(REDIRECT, redirect);
        let head = format!(
            "POST /api/oauth/approve HTTP/1.1\r\nOrigin: http://localhost\r\nCookie: {cookie}"
        );
        let given = format!(r#"{{"query":"{wanted}&scope=terminal","scopes":"terminal"}}"#);
        asked(&server, &head, &given)
    };
    let code = code(&ask(&client, REDIRECT));
    let tokens = body(&exchange(&server, &client, (&code, VERIFIER)));
    assert!(tokens.get("refresh_token").is_none());
    let token = text(&tokens, "access_token");
    let site = format!("GET /api/me HTTP/1.1\r\nCookie: entry={token}");
    assert!(asked(&server, &site, "").contains(r#""name":"bia""#));
    let far = r#"{"client_name":"Far","redirect_uris":["https://far.test/cb"]}"#;
    let far = text(&body(&posted(&server, "/oauth/register", far)), "client_id");
    assert!(ask(&far, "https%3A%2F%2Ffar.test%2Fcb").starts_with("HTTP/1.1 400"));
    server.stop();
}

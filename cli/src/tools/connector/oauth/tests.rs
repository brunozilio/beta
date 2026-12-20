use super::*;
use testkit::ScriptedHttp;

const SERVER_META: &str = r#"{"issuer":"https://as.test","authorization_endpoint":"https://as.test/authorize","token_endpoint":"https://as.test/token"}"#;

#[test]
fn the_challenge_points_at_the_metadata_and_its_scopes_win_over_the_published_ones() {
    let http = ScriptedHttp::default();
    http.says(
        401,
        "",
        &[(
            "WWW-Authenticate",
            r#"Bearer resource_metadata="https://meta.test/prm", scope="files:read""#,
        )],
    );
    http.says(
        200,
        r#"{"authorization_servers":["https://as.test/"],"scopes_supported":["all"]}"#,
        &[],
    );
    http.says(200, SERVER_META, &[]);
    let server = discovered(&http, "https://mcp.test/mcp").unwrap();
    assert_eq!(server.issuer, "https://as.test");
    assert_eq!(server.token, "https://as.test/token");
    assert_eq!(server.scopes, ["files:read"]);
    let calls = http.calls.lock().unwrap();
    assert_eq!(calls[1].0, "https://meta.test/prm");
    assert_eq!(
        calls[2].0,
        "https://as.test/.well-known/oauth-authorization-server"
    );
}

fn signing_with(names_itself: bool) -> Server {
    Server {
        issuer: "https://as.test".to_string(),
        names_itself,
        ..Server::default()
    }
}

#[test]
fn an_answer_is_taken_only_from_the_server_the_sign_in_was_sent_to() {
    let promised = signing_with(true);
    assert!(answered_by(&promised, "code=c&state=s&iss=https%3A%2F%2Fas.test").is_ok());
    let missing = answered_by(&promised, "code=c&state=s").unwrap_err();
    assert!(missing.contains("did not name"));
    let other = answered_by(&promised, "code=c&iss=https%3A%2F%2Fevil.test").unwrap_err();
    assert!(other.contains("another authorization server"));
    let unadorned = signing_with(false);
    assert!(answered_by(&unadorned, "code=c&state=s").is_ok());
    assert!(answered_by(&unadorned, "code=c&iss=https%3A%2F%2Fevil.test").is_err());
}

#[test]
fn the_issuer_is_compared_exactly_with_no_normalization() {
    let server = signing_with(true);
    for near in [
        "https://as.test/",
        "HTTPS://as.test",
        "https://AS.test",
        "https://as.test:443",
    ] {
        let asked = format!("iss={}", near);
        assert!(answered_by(&server, &asked).is_err(), "{near}");
    }
}

#[test]
fn the_metadata_says_whether_the_server_names_itself_in_its_answers() {
    let http = ScriptedHttp::default();
    http.says(404, "", &[]);
    http.says(404, "", &[]);
    http.says(404, "", &[]);
    let promising = SERVER_META.replace(
        r#""issuer""#,
        r#""authorization_response_iss_parameter_supported":true,"issuer""#,
    );
    http.says(200, &promising, &[]);
    let server = discovered(&http, "https://as.test/mcp").unwrap();
    assert!(server.names_itself);
}

#[test]
fn metadata_from_another_issuer_is_not_trusted() {
    let http = ScriptedHttp::default();
    let other = SERVER_META.replace(
        r#""issuer":"https://as.test""#,
        r#""issuer":"https://evil.test""#,
    );
    http.says(200, &other, &[]);
    http.says(404, "", &[]);
    assert!(described(&http, "https://as.test").is_none());
}

#[test]
fn plain_http_is_safe_only_for_a_loopback_host() {
    for url in [
        "https://as.test/token",
        "http://localhost/token",
        "http://localhost:8080/token",
        "http://127.0.0.1:9/t",
        "http://[::1]:9/t",
        "http://localhost",
    ] {
        assert!(safe(url), "{url}");
    }
    for url in [
        "http://localhost.evil.test/token",
        "http://localhost@evil.test/token",
        "http://evil.test/localhost",
        "http://127.0.0.1.evil.test/",
        "http://[::1].evil.test/",
        "ftp://localhost/",
    ] {
        assert!(!safe(url), "{url}");
    }
}

use super::{Reply, challenge, claims, form, query, standard};
use sdk::Tokens;

#[test]
fn forms_escape_like_the_url_search_params_of_a_browser() {
    assert_eq!(
        form(&[("scope", "user:profile user:inference"), ("a", "b&c")]),
        "scope=user%3Aprofile+user%3Ainference&a=b%26c"
    );
    assert_eq!(
        query("?code=c%20d&state=r2x32&flag"),
        vec![
            ("code".into(), "c d".into()),
            ("state".into(), "r2x32".into()),
            ("flag".into(), String::new())
        ]
    );
}

#[test]
fn the_pkce_challenge_is_the_url_safe_sha256_of_the_verifier() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn a_token_answer_keeps_the_previous_refresh_token_and_reads_the_email_from_the_claims() {
    let body = r#"{"access_token":"a","expires_in":3600,"id_token":"x.eyJlbWFpbCI6ImFAYi5jIiwic3ViIjoidTEifQ.y"}"#;
    let previous = Tokens {
        refresh_token: "old".into(),
        ..Tokens::default()
    };
    let tokens = standard(&Reply {
        status: 200,
        body,
        previous: Some(&previous),
        email: None,
        now_ms: 0,
    });
    let tokens = tokens.unwrap_or_default();
    assert_eq!(
        (tokens.refresh_token.as_str(), tokens.expires_at.as_deref()),
        ("old", Some("1970-01-01T01:00:00Z"))
    );
    assert_eq!(
        (tokens.email.as_deref(), tokens.subject.as_deref()),
        (Some("a@b.c"), Some("u1"))
    );
    assert!(
        standard(&Reply {
            status: 400,
            body,
            previous: None,
            email: None,
            now_ms: 0
        })
        .is_err()
    );
    assert!(claims("nope").is_none());
}

#[test]
fn a_refused_token_request_says_why_in_a_short_line() {
    let refused = |status: u16, body: &str| {
        standard(&Reply {
            status,
            body,
            previous: None,
            email: None,
            now_ms: 0,
        })
        .err()
        .unwrap_or_default()
    };
    let limited = r#"{"error":{"type":"rate_limit_error","message":"Rate limited. Please try again later."}}"#;
    assert_eq!(
        refused(429, limited),
        "token endpoint returned HTTP 429 (Rate limited. Please try again later.); sign in again"
    );
    let grant = r#"{"error":"invalid_grant","error_description":"Invalid 'code' in request."}"#;
    assert!(refused(400, grant).contains("(Invalid 'code' in request.)"));
    assert_eq!(
        refused(502, "<html>"),
        "token endpoint returned HTTP 502; sign in again"
    );
}

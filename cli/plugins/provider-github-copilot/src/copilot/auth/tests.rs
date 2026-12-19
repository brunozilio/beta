use crate::copilot::Copilot;
use builtin::ai_providers::support::host::{Env, FakeHost};
use sdk::{Config, Provider};

fn code(interval: u64, expires: u64) -> String {
    format!(
        r#"{{"device_code":"dc","user_code":"AB12-CD34","verification_uri":"https://github.com/login/device","interval":{interval},"expires_in":{expires}}}"#
    )
}

fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
    let host = replies
        .iter()
        .fold(FakeHost::default(), |host, (status, body)| {
            host.reply(*status, body)
        });
    let env = Env::new(Copilot.settings(), host);
    (crate::copilot::sign_in(&env.ctx()), env)
}

#[test]
fn the_device_flow_waits_for_approval_and_finds_the_account_api() {
    let (config, env) = signed(&[
        (200, &code(5, 900)),
        (200, r#"{"error":"authorization_pending"}"#),
        (200, r#"{"error":"slow_down","interval":10}"#),
        (200, r#"{"access_token":"gho_new","token_type":"bearer"}"#),
        (
            200,
            r#"{"login":"u","endpoints":{"api":"https://api.individual.githubcopilot.com"}}"#,
        ),
    ]);
    let config = config.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        *env.host.opened.borrow(),
        vec![(
            "https://github.com/login/device".to_string(),
            Some("AB12-CD34".to_string())
        )]
    );
    assert_eq!(*env.host.waits.borrow(), vec![6, 6, 15]);
    assert_eq!(
        (config.access_token(), config.base_url.as_str()),
        ("gho_new", "https://api.individual.githubcopilot.com")
    );
    let sent = env.host.sent.borrow();
    assert_eq!(
        sent[0].body,
        "client_id=Ov23ctDVkRmgkPke0Mmm&scope=read%3Auser"
    );
    assert!(
        sent[1]
            .body
            .ends_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
    );
    assert_eq!(
        (sent[4].method, sent[4].url.as_str()),
        ("GET", "https://api.github.com/copilot_internal/user")
    );
}

#[test]
fn pacing_follows_the_copilot_cli() {
    let (config, env) = signed(&[
        (200, &code(5, 900)),
        (200, r#"{"error":"slow_down","interval":10}"#),
        (200, r#"{"error":"slow_down"}"#),
        (200, r#"{"error":"slow_down","interval":58}"#),
        (200, r#"{"access_token":"gho_1"}"#),
        (200, r#"{"login":"u"}"#),
    ]);
    assert!(config.is_ok());
    assert_eq!(*env.host.waits.borrow(), vec![6, 15, 15, 60]);
}

#[test]
fn a_refused_or_expired_code_ends_the_sign_in_and_a_bad_answer_is_an_error() {
    let denied = signed(&[
        (200, &code(5, 10)),
        (
            200,
            r#"{"error":"access_denied","error_description":"denied"}"#,
        ),
    ])
    .0;
    assert!(denied.is_err_and(|error| error.contains("denied")));
    let pending = (200, r#"{"error":"authorization_pending"}"#);
    let expired = signed(&[(200, &code(5, 10)), pending, pending]).0;
    assert!(expired.is_err_and(|error| error.contains("expired")));
    assert!(signed(&[(400, &code(5, 899))]).0.is_err());
    assert!(signed(&[(200, "{}")]).0.is_err());
    assert!(signed(&[(200, &code(5, 900)), (500, "")]).0.is_err());
}

#[test]
fn the_api_base_comes_from_the_copilot_user() {
    let base = |user: (u16, &str)| {
        signed(&[
            (200, &code(5, 900)),
            (200, r#"{"access_token":"gho_1"}"#),
            user,
        ])
        .0
        .map(|config| config.base_url)
    };
    assert_eq!(
        base((
            200,
            r#"{"endpoints":{"api":"https://api.business.githubcopilot.com/"}}"#
        )),
        Ok("https://api.business.githubcopilot.com".to_string())
    );
    assert_eq!(
        base((200, r#"{"login":"u"}"#)),
        Ok("https://api.githubcopilot.com".to_string())
    );
    assert_eq!(
        base((200, r#"{"endpoints":{"api":"http://evil"}}"#)),
        Ok("https://api.githubcopilot.com".to_string())
    );
    assert!(base((404, "")).is_err_and(|error| error.contains("no Copilot subscription")));
}

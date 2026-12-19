use crate::antigravity::Antigravity;
use crate::antigravity::testing::{SECRET, env, env_with};
use builtin::ai_providers::jv::Jv;
use builtin::ai_providers::support::host::{Env, FakeHost};
use builtin::ai_providers::support::oauth::challenge;
use json::Value;
use sdk::{Config, Session, TokenAnswer, Tokens};

const CLIENT: &str = "1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com";
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const USERINFO: &str = "https://www.googleapis.com/oauth2/v1/userinfo?alt=json";
const LOAD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:loadCodeAssist";
const ONBOARD: &str = "https://daily-cloudcode-pa.googleapis.com/v1internal:onboardUser";
const TOKENS: &str = r#"{"access_token":"a","refresh_token":"r","expires_in":3599}"#;

fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
    let host = replies
        .iter()
        .fold(FakeHost::default(), |host, (status, body)| {
            host.reply(*status, body)
        })
        .visit("/oauth-callback", "code=c&state=r2x32&scope=x");
    let env = env_with(host);
    (crate::antigravity::sign_in(&env.ctx()), env)
}

fn account(replies: &[(u16, &str)]) -> Option<String> {
    signed(replies)
        .0
        .ok()
        .and_then(|config| config.auth)
        .map(|auth| auth.account_id)
}

fn sent_urls(env: &Env) -> Vec<String> {
    env.host
        .sent
        .borrow()
        .iter()
        .map(|s| s.url.clone())
        .collect()
}

fn onboarded_with(loaded: &str) -> Env {
    let done = r#"{"done":true,"response":{"cloudaicompanionProject":{"id":"p"}}}"#;
    let (config, env) = signed(&[(200, TOKENS), (200, loaded), (200, done)]);
    assert_eq!(config.map(|c| c.account().to_string()), Ok("p".to_string()));
    env
}

fn tier(env: &Env) -> String {
    let sent = env.host.sent.borrow();
    assert_eq!(sent[2].url, ONBOARD);
    json::parse(&sent[2].body)
        .map(|body| body.text("tier_id").to_string())
        .unwrap_or_default()
}

#[test]
fn the_browser_asks_google_for_offline_access_with_pkce() {
    let (config, env) = signed(&[
        (200, TOKENS),
        (200, r#"{"cloudaicompanionProject":"proj-1"}"#),
    ]);
    assert!(config.is_ok());
    let url = env.host.opened.borrow()[0].0.clone();
    assert!(url.starts_with(&format!("{AUTHORIZE}?client_id={CLIENT}")));
    for wanted in [
        "redirect_uri=http%3A%2F%2Flocalhost%3A51121%2Foauth-callback".to_string(),
        "scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fcloud-platform+".to_string(),
        format!(
            "code_challenge={}&code_challenge_method=S256&state=r2x32&access_type=offline&prompt=consent",
            challenge("r1x64")
        ),
    ] {
        assert!(url.contains(&wanted), "{wanted}");
    }
}

#[test]
fn the_code_and_the_refresh_token_go_to_google_as_a_form() {
    let (config, env) = signed(&[
        (200, TOKENS),
        (200, r#"{"cloudaicompanionProject":"proj-1"}"#),
    ]);
    assert!(config.is_ok());
    let first = env.host.first();
    assert_eq!(first.url, TOKEN);
    assert!(first.body.contains("grant_type=authorization_code"));
    assert!(first.body.contains("code_verifier=r1x64"));
    assert!(first.body.contains(&format!("client_secret={SECRET}")));
    let previous = Tokens {
        access_token: "a".to_string(),
        refresh_token: "r0".to_string(),
        ..Tokens::default()
    };
    let refreshed = Antigravity
        .refresh(&env.ctx(), &previous)
        .unwrap_or_else(|| panic!("no form"));
    assert_eq!(refreshed.url, TOKEN);
    assert_eq!(refreshed.content_type, "application/x-www-form-urlencoded");
    assert!(
        refreshed
            .body
            .contains("grant_type=refresh_token&refresh_token=r0")
    );
    assert!(refreshed.body.contains(&format!("client_id={CLIENT}")));
}

#[test]
fn a_refresh_keeps_the_project_the_refresh_token_and_the_email() {
    let previous = Tokens {
        access_token: "old".to_string(),
        refresh_token: "r0".to_string(),
        account_id: "proj-1".to_string(),
        email: Some("me@example.com".to_string()),
        ..Tokens::default()
    };
    let now = 1_795_000_000_000;
    let answer = |status: u16, body: &str, previous: Option<&Tokens>| {
        Antigravity.tokens(
            &env().ctx(),
            &TokenAnswer {
                status,
                body,
                previous,
                now_ms: now,
            },
        )
    };
    let fresh = answer(
        200,
        r#"{"access_token":"new","expires_in":3599}"#,
        Some(&previous),
    )
    .unwrap_or_default();
    assert_eq!(
        (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
        ("new", "r0")
    );
    assert_eq!(fresh.account_id, "proj-1");
    assert_eq!(fresh.email.as_deref(), Some("me@example.com"));
    assert!(fresh.expires_at.is_some());
    assert!(answer(400, r#"{"error":"invalid_grant"}"#, Some(&previous)).is_err());
    assert!(answer(200, r#"{"access_token":"a"}"#, None).is_err());
}

#[test]
fn the_project_is_read_as_a_name_or_an_object_and_otherwise_onboarded() {
    let project = |loaded: &str| account(&[(200, TOKENS), (200, loaded)]);
    assert_eq!(
        project(r#"{"cloudaicompanionProject":"p-1"}"#).as_deref(),
        Some("p-1")
    );
    assert_eq!(
        project(r#"{"cloudaicompanionProject":{"id":"p-2"}}"#).as_deref(),
        Some("p-2")
    );
    for empty in [r#"{"cloudaicompanionProject":""}"#, "{}"] {
        let (_, env) = signed(&[(200, TOKENS), (200, empty)]);
        assert_eq!(sent_urls(&env)[2], ONBOARD);
    }
}

#[test]
fn onboarding_takes_the_default_tier_and_waits_until_done() {
    let legacy =
        r#"{"allowedTiers":[{"id":"legacy-tier"},{"id":"standard-tier","isDefault":true}]}"#;
    assert_eq!(tier(&onboarded_with(legacy)), "standard-tier");
    assert_eq!(
        tier(&onboarded_with(
            r#"{"allowedTiers":[{"id":"legacy-tier"}]}"#
        )),
        "legacy-tier"
    );
    assert_eq!(
        tier(&onboarded_with(r#"{"currentTier":{"id":"g1-pro-tier"}}"#)),
        "g1-pro-tier"
    );
    let env = onboarded_with("{}");
    assert_eq!(tier(&env), "free-tier");
    let body = json::parse(&env.host.sent.borrow()[2].body).unwrap_or(Value::Null);
    assert_eq!(body.at("metadata").text("ide_type"), "ANTIGRAVITY");
    assert!(env.host.waits.borrow().is_empty());
}

#[test]
fn an_account_without_a_project_is_onboarded_until_done() {
    let (config, env) = signed(&[
        (200, TOKENS),
        (
            200,
            r#"{"allowedTiers":[{"id":"free-tier","isDefault":true}]}"#,
        ),
        (200, r#"{"done":false}"#),
        (
            200,
            r#"{"done":true,"response":{"cloudaicompanionProject":{"id":"proj-2"}}}"#,
        ),
        (404, ""),
    ]);
    let auth = config
        .unwrap_or_else(|e| panic!("{e}"))
        .auth
        .unwrap_or_default();
    assert_eq!(auth.account_id, "proj-2");
    assert_eq!(auth.email, None);
    assert!(
        env.host.sent.borrow()[2]
            .body
            .contains(r#""tier_id":"free-tier""#)
    );
    assert_eq!(*env.host.waits.borrow(), vec![5]);
}

#[test]
fn without_any_project_the_shared_default_is_used() {
    let found = account(&[(200, TOKENS), (500, ""), (500, ""), (500, "")]);
    assert_eq!(found.as_deref(), Some("rising-fact-p41fc"));
}

#[test]
fn a_sign_in_finds_the_accounts_project_and_email() {
    let (config, env) = signed(&[
        (200, TOKENS),
        (
            200,
            r#"{"cloudaicompanionProject":"proj-1","currentTier":{"id":"free-tier"}}"#,
        ),
        (200, r#"{"email":"me@example.com"}"#),
    ]);
    let auth = config
        .unwrap_or_else(|e| panic!("{e}"))
        .auth
        .unwrap_or_default();
    assert_eq!(
        (auth.access_token.as_str(), auth.account_id.as_str()),
        ("a", "proj-1")
    );
    assert_eq!(auth.email.as_deref(), Some("me@example.com"));
    assert_eq!(sent_urls(&env), vec![TOKEN, LOAD, USERINFO]);
    let (config, _) = signed(&[
        (200, TOKENS),
        (200, r#"{"cloudaicompanionProject":"p"}"#),
        (200, r#"{"id":"1"}"#),
    ]);
    assert_eq!(config.ok().and_then(|c| c.auth).and_then(|a| a.email), None);
}

#[test]
fn a_refused_code_fails_the_sign_in_and_tells_the_browser() {
    let (config, env) = signed(&[(400, r#"{"error":"invalid_grant"}"#)]);
    assert!(config.is_err());
    assert!(env.host.answered.borrow()[0].starts_with("failed"));
}

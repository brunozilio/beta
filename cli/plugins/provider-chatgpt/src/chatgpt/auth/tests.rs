use crate::chatgpt::Chatgpt;
use crate::chatgpt::testing::env;
use builtin::ai_providers::support::host::{Env, FakeHost};
use json::Value;
use sdk::{Provider, Session, TokenAnswer, Tokens};

fn jwt(claims: &str) -> String {
    format!("h.{}.s", encoding::base64::encode_url(claims.as_bytes()))
}

fn answer(body: &str, previous: Option<&Tokens>) -> Result<Tokens, String> {
    Chatgpt.tokens(
        &env().ctx(),
        &TokenAnswer {
            status: 200,
            body,
            previous,
            now_ms: 0,
        },
    )
}

fn account_of(access: &str) -> Result<String, String> {
    let body = json::Value::Object(vec![
        (
            "access_token".to_string(),
            Value::String(access.to_string()),
        ),
        ("refresh_token".to_string(), Value::String("r".to_string())),
        ("expires_in".to_string(), Value::Number(3600.0)),
    ])
    .to_json();
    answer(&body, None).map(|tokens| tokens.account_id)
}

#[test]
fn the_account_comes_from_any_of_the_three_claims() {
    let nested = jwt(r#"{"https://api.openai.com/auth":{"chatgpt_account_id":"a1"}}"#);
    assert_eq!(account_of(&nested), Ok("a1".to_string()));
    assert_eq!(
        account_of(&jwt(r#"{"chatgpt_account_id":"a2"}"#)),
        Ok("a2".to_string())
    );
    assert_eq!(
        account_of(&jwt(r#"{"organizations":[{"id":"a3"}]}"#)),
        Ok("a3".to_string())
    );
    assert!(account_of("not-a-jwt").is_err());
}

#[test]
fn the_id_token_names_the_account_when_the_access_token_does_not() {
    let response = |claims: &str| {
        format!(
            r#"{{"access_token":"{}","id_token":"{}","refresh_token":"r","expires_in":3600}}"#,
            jwt("{}"),
            jwt(claims)
        )
    };
    let account = |claims: &str| answer(&response(claims), None).map(|t| t.account_id);
    assert_eq!(
        account(r#"{"https://api.openai.com/auth":{"chatgpt_account_id":"acct-id"}}"#),
        Ok("acct-id".to_string())
    );
    assert_eq!(
        account(r#"{"chatgpt_account_id":"acct-flat"}"#),
        Ok("acct-flat".to_string())
    );
    assert_eq!(
        account(r#"{"organizations":[{"id":"org-1"}]}"#),
        Ok("org-1".to_string())
    );
    assert!(account("{}").is_err());
}

#[test]
fn a_refresh_keeps_the_account_and_token_the_answer_omits() {
    let previous = Tokens {
        access_token: "old".to_string(),
        refresh_token: "r0".to_string(),
        account_id: "acct".to_string(),
        ..Tokens::default()
    };
    let fresh = Chatgpt
        .tokens(
            &env().ctx(),
            &TokenAnswer {
                status: 200,
                body: r#"{"access_token":"new","expires_in":60}"#,
                previous: Some(&previous),
                now_ms: 1_795_000_000_000,
            },
        )
        .unwrap_or_default();
    assert_eq!(
        (fresh.refresh_token.as_str(), fresh.account_id.as_str()),
        ("r0", "acct")
    );
    assert_eq!(
        fresh
            .expires_at
            .as_deref()
            .and_then(builtin::ai_providers::support::time::parse),
        Some(1_795_000_060_000)
    );
}

#[test]
fn a_refused_refresh_is_an_authentication_failure() {
    let refused = Chatgpt.tokens(
        &env().ctx(),
        &TokenAnswer {
            status: 401,
            body: "{}",
            previous: None,
            now_ms: 0,
        },
    );
    assert!(refused.is_err());
    assert!(Chatgpt.retries_after_refresh(401));
    assert!(!Chatgpt.retries_after_refresh(403));
}

#[test]
fn the_refresh_is_a_form_with_the_client() {
    let previous = Tokens {
        access_token: "a".to_string(),
        refresh_token: "r0".to_string(),
        ..Tokens::default()
    };
    let form = Chatgpt
        .refresh(&env().ctx(), &previous)
        .unwrap_or_else(|| panic!("no form"));
    assert_eq!(form.url, "https://auth.openai.com/oauth/token");
    assert_eq!(form.content_type, "application/x-www-form-urlencoded");
    assert!(form.body.contains("grant_type=refresh_token"));
    assert!(form.body.contains("refresh_token=r0"));
    assert!(form.body.contains("client_id=app_EMoamEEZ73f0CkXaXp7hrann"));
    let empty = Tokens::default();
    assert!(Chatgpt.refresh(&env().ctx(), &empty).is_none());
}

#[test]
fn the_code_is_exchanged_with_a_form_without_state() {
    let tokens = format!(
        r#"{{"access_token":"{}","refresh_token":"r","expires_in":3600}}"#,
        jwt(r#"{"chatgpt_account_id":"acct"}"#)
    );
    let host = FakeHost::default()
        .reply(200, &tokens)
        .visit("/auth/callback", "code=c&state=r2x16");
    let env = Env::new(Chatgpt.settings(), host);
    let config = crate::chatgpt::sign_in(&env.ctx()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(config.account(), "acct");
    let opened = env.host.opened.borrow()[0].0.clone();
    assert!(opened.starts_with("https://auth.openai.com/oauth/authorize?"));
    assert!(opened.contains("originator=codex_cli_rs"));
    let first = env.host.first();
    assert_eq!(first.url, "https://auth.openai.com/oauth/token");
    assert!(
        first
            .body
            .contains("client_id=app_EMoamEEZ73f0CkXaXp7hrann")
    );
    assert!(!first.body.contains("state"));
    assert!(
        first
            .body
            .contains("redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback")
    );
    assert_eq!(*env.host.answered.borrow(), vec!["done".to_string()]);
}

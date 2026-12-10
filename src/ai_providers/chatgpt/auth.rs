use super::Chatgpt;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::support::flow::{self, Browser};
use crate::ai_providers::support::oauth::{self, Reply, claims, form, form_request};
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

fn account_in(ctx: &Ctx, jwt: &str) -> Option<String> {
    let found = claims(jwt)?;
    let text = |value: &Value| Some(value.as_text().trim().to_string()).filter(|t| !t.is_empty());
    text(
        found
            .at(ctx.settings.get("account_claim"))
            .at("chatgpt_account_id"),
    )
    .or_else(|| text(found.at("chatgpt_account_id")))
    .or_else(|| {
        found
            .list("organizations")
            .first()
            .and_then(|first| text(first.at("id")))
    })
}

impl Chatgpt {
    fn request(&self, ctx: &Ctx, pairs: &[(&str, &str)]) -> Form {
        let mut all = pairs.to_vec();
        all.push(("client_id", ctx.settings.get("client_id")));
        form_request(ctx.settings.get("token_url"), &all)
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let settings = ctx.settings;
        let query = form(&[
            ("response_type", "code"),
            ("client_id", settings.get("client_id")),
            ("redirect_uri", redirect),
            ("scope", settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("id_token_add_organizations", "true"),
            ("codex_cli_simplified_flow", "true"),
            ("originator", settings.get("originator")),
        ]);
        format!("{}?{query}", settings.get("authorize_url"))
    }
}

impl Session for Chatgpt {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(self.request(
            ctx,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        let mut fresh = oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })?;
        let value = parse(answer.body).unwrap_or(Value::Null);
        let found = account_in(ctx, value.text("id_token"))
            .or_else(|| account_in(ctx, value.text("access_token")))
            .or_else(|| {
                answer
                    .previous
                    .map(|previous| previous.account_id.trim().to_string())
                    .filter(|id| !id.is_empty())
            })
            .ok_or("ChatGPT access token has no account id; sign in again")?;
        fresh.account_id = found;
        Ok(fresh)
    }
}

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let authorize = |challenge: &str, state: &str, redirect: &str| {
        Chatgpt.authorize(ctx, challenge, state, redirect)
    };
    let exchange = |code: &str, _state: &str, verifier: &str, redirect: &str| {
        Chatgpt.request(
            ctx,
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect),
            ],
        )
    };
    let tokens = |answer: &TokenAnswer| Chatgpt.tokens(ctx, answer);
    let flow = Browser {
        state_bytes: 16,
        authorize: &authorize,
        exchange: &exchange,
        tokens: &tokens,
    };
    let auth = flow::browser(ctx, &flow)?;
    Ok(Config {
        auth: Some(auth),
        ..Config::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::chatgpt::Chatgpt;
    use crate::ai_providers::chatgpt::testing::env;
    use crate::ai_providers::support::host::{Env, FakeHost};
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
                .and_then(crate::ai_providers::support::time::parse),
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
        let config = Chatgpt
            .sign_in(&env.ctx())
            .unwrap_or_else(|e| panic!("{e}"));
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
}

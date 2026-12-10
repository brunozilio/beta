use super::Claude;
use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::support::flow::{self, Browser};
use crate::ai_providers::support::oauth::{self, Reply};
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

fn account_email(body: &str) -> Option<String> {
    let value = crate::ai_providers::jv::parse(body)?;
    value
        .at("account")
        .get("email_address")
        .and_then(Value::as_str)
        .map(str::to_string)
}

impl Claude {
    fn request(&self, ctx: &Ctx, pairs: &[(&str, &str)]) -> Form {
        let mut body: Vec<(String, Value)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.jx()))
            .collect();
        body.push(("client_id".to_string(), ctx.settings.get("client_id").jx()));
        let mut form = oauth::json_request(ctx.settings.get("token_url"), Value::Object(body));
        let agent = ctx.settings.get("user_agent");
        if !agent.is_empty() {
            form.headers
                .push(("user-agent".to_string(), agent.to_string()));
        }
        form
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let query = oauth::form(&[
            ("code", "true"),
            ("client_id", ctx.settings.get("client_id")),
            ("response_type", "code"),
            ("redirect_uri", redirect),
            ("scope", ctx.settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
        ]);
        format!("{}?{query}", ctx.settings.get("authorize_url"))
    }
}

impl Session for Claude {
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

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: account_email(answer.body),
            now_ms: answer.now_ms,
        })
    }
}

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let authorize = |challenge: &str, state: &str, redirect: &str| {
        Claude.authorize(ctx, challenge, state, redirect)
    };
    let exchange = |code: &str, state: &str, verifier: &str, redirect: &str| {
        Claude.request(
            ctx,
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect),
                ("state", state),
            ],
        )
    };
    let tokens = |answer: &TokenAnswer| Claude.tokens(ctx, answer);
    let flow = Browser {
        state_bytes: 32,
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
    use crate::ai_providers::claude::Claude;
    use crate::ai_providers::claude::testing::env;
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::support::host::{Env, FakeHost};
    use json::Value;
    use sdk::{Provider, Session, Tokens};

    #[test]
    fn the_refresh_sends_the_refresh_token_with_the_client_and_needs_one() {
        let previous = Tokens {
            access_token: "a".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let env = env();
        let form = Claude
            .refresh(&env.ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(form.url, env.settings.get("token_url"));
        assert!(form.body.contains("\"grant_type\":\"refresh_token\""));
        assert!(form.body.contains("\"refresh_token\":\"r0\""));
        assert!(form.body.contains("\"client_id\""));
        assert!(
            form.headers
                .iter()
                .any(|(name, value)| name == "user-agent" && !value.is_empty())
        );
        assert!(Claude.refresh(&env.ctx(), &Tokens::default()).is_none());
        assert!(Claude.session().is_some());
    }

    #[test]
    fn the_browser_is_sent_with_the_profile_and_inference_scopes_and_the_code_is_exchanged_as_json_with_the_state()
     {
        let host = FakeHost::default()
            .reply(
                200,
                r#"{"access_token":"a","refresh_token":"r","expires_in":3600}"#,
            )
            .visit("/callback", "code=c&state=r2x32");
        let env = Env::new(Claude.settings(), host);
        let config = Claude.sign_in(&env.ctx()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.access_token(), "a");
        let url = env.host.opened.borrow()[0].0.clone();
        assert!(url.starts_with("https://claude.com/cai/oauth/authorize?code=true&client_id="));
        assert!(url.contains("scope=user%3Aprofile+user%3Ainference&"));
        let first = env.host.first();
        assert_eq!(first.url, "https://platform.claude.com/v1/oauth/token");
        let agent = first.headers.iter().find(|(name, _)| name == "user-agent");
        assert!(agent.is_some_and(|(_, value)| value.starts_with("claude-cli/")));
        let body = json::parse(&first.body).unwrap_or(Value::Null);
        assert_eq!(
            (
                body.text("state"),
                body.text("client_id"),
                body.text("code")
            ),
            ("r2x32", "9d1c250a-e61b-44d9-88ed-5944d1962f5e", "c")
        );
        assert_eq!(*env.host.answered.borrow(), vec!["done".to_string()]);
    }
}

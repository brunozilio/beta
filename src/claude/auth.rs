use super::Claude;
use builtin::ai_providers::jv::{Jv, Jx};
use builtin::ai_providers::support::flow::{self, Browser};
use builtin::ai_providers::support::oauth::{self, Reply};
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

fn account_email(body: &str) -> Option<String> {
    let value = builtin::ai_providers::jv::parse(body)?;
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
mod tests;

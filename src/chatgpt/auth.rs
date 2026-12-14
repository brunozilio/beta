use super::Chatgpt;
use builtin::ai_providers::jv::{Jv, parse};
use builtin::ai_providers::support::flow::{self, Browser};
use builtin::ai_providers::support::oauth::{self, Reply, claims, form, form_request};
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
mod tests;

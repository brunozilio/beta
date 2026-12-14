use super::Antigravity;
use super::encode::user_agent;
use builtin::ai_providers::jv::{Jv, parse};
use builtin::ai_providers::support::flow::{self, Browser};
use builtin::ai_providers::support::oauth::{self, Reply, form, form_request};
use builtin::ai_providers::support::{bearer, email, pair, text_field, text_value};
use builtin::obj;
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

const FREE_TIER: &str = "free-tier";

const ONBOARD_ATTEMPTS: u32 = 10;
const ONBOARD_WAIT: u64 = 5;

fn project_of(value: &Value) -> Option<String> {
    let project = value.at("cloudaicompanionProject");
    text_value(project).or_else(|| text_field(project, "id"))
}

fn tier_of(value: &Value) -> String {
    let id = |tier: &Value| Some(tier.text("id").to_string()).filter(|id| !id.is_empty());
    let tiers = value.list("allowedTiers");
    tiers
        .iter()
        .find(|tier| tier.at("isDefault") == &Value::Bool(true))
        .and_then(id)
        .or_else(|| tiers.first().and_then(id))
        .or_else(|| id(value.at("currentTier")))
        .unwrap_or_else(|| FREE_TIER.to_string())
}

impl Antigravity {
    fn secret_pairs<'a>(&self, ctx: &'a Ctx) -> [(&'static str, &'a str); 2] {
        [
            ("client_id", ctx.settings.get("client_id")),
            ("client_secret", ctx.settings.get("client_secret")),
        ]
    }

    fn token_form(&self, ctx: &Ctx, rest: &[(&str, &str)]) -> Form {
        let mut pairs: Vec<(&str, &str)> = self.secret_pairs(ctx).to_vec();
        pairs.extend_from_slice(rest);
        form_request(ctx.settings.get("token_url"), &pairs)
    }

    fn authorize(&self, ctx: &Ctx, challenge: &str, state: &str, redirect: &str) -> String {
        let settings = ctx.settings;
        let query = form(&[
            ("client_id", settings.get("client_id")),
            ("response_type", "code"),
            ("redirect_uri", redirect),
            ("scope", settings.get("scopes")),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
            ("state", state),
            ("access_type", "offline"),
            ("prompt", "consent"),
        ]);
        format!("{}?{query}", settings.get("authorize_url"))
    }

    fn assist(&self, ctx: &Ctx, token: &str, method: &str, body: &Value) -> Option<Value> {
        let headers = vec![
            bearer(token),
            pair("content-type", "application/json"),
            pair("user-agent", &user_agent(ctx)),
        ];
        let url = format!("{}/v1internal:{method}", ctx.settings.get("api"));
        let reached = ctx.http.post(&url, &headers, &body.to_json()).ok()?;
        if reached.status == 200 {
            parse(&reached.body)
        } else {
            None
        }
    }

    fn project(&self, ctx: &Ctx, token: &str) -> String {
        let probe = obj! { "metadata" => obj! { "ideType" => "ANTIGRAVITY" } };
        let loaded = self.assist(ctx, token, "loadCodeAssist", &probe);
        if let Some(found) = loaded.as_ref().and_then(project_of) {
            return found;
        }
        let tier = loaded
            .as_ref()
            .map_or_else(|| FREE_TIER.to_string(), tier_of);
        let body = obj! {
            "tier_id" => tier,
            "metadata" => obj! {
                "ide_type" => "ANTIGRAVITY",
                "ide_version" => ctx.settings.get("version"),
                "ide_name" => "antigravity",
            },
        };
        for attempt in 0..ONBOARD_ATTEMPTS {
            let Some(answer) = self.assist(ctx, token, "onboardUser", &body) else {
                break;
            };
            if answer.at("done") == &Value::Bool(true) {
                return project_of(answer.at("response"))
                    .unwrap_or_else(|| ctx.settings.get("default_project").to_string());
            }
            if attempt + 1 < ONBOARD_ATTEMPTS {
                ctx.clock.sleep(ONBOARD_WAIT);
            }
        }
        ctx.settings.get("default_project").to_string()
    }

    fn email(&self, ctx: &Ctx, token: &str) -> Option<String> {
        let reached = ctx
            .http
            .get(ctx.settings.get("userinfo_url"), &[bearer(token)])
            .ok()?;
        if reached.status != 200 {
            return None;
        }
        email(parse(&reached.body)?.text("email"))
    }
}

impl Session for Antigravity {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(self.token_form(
            ctx,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        let mut fresh = oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })?;
        if fresh.refresh_token.is_empty() {
            return Err("Google returned no refresh token; sign in again".to_string());
        }
        fresh.account_id = answer
            .previous
            .map(|previous| previous.account_id.clone())
            .unwrap_or_default();
        Ok(fresh)
    }
}

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let authorize = |challenge: &str, state: &str, redirect: &str| {
        Antigravity.authorize(ctx, challenge, state, redirect)
    };
    let exchange = |code: &str, _state: &str, verifier: &str, redirect: &str| {
        Antigravity.token_form(
            ctx,
            &[
                ("code", code),
                ("grant_type", "authorization_code"),
                ("redirect_uri", redirect),
                ("code_verifier", verifier),
            ],
        )
    };
    let tokens = |answer: &TokenAnswer| Antigravity.tokens(ctx, answer);
    let flow = Browser {
        state_bytes: 32,
        authorize: &authorize,
        exchange: &exchange,
        tokens: &tokens,
    };
    let mut auth = flow::browser(ctx, &flow)?;
    auth.account_id = Antigravity.project(ctx, &auth.access_token);
    if auth.email.is_none() {
        auth.email = Antigravity.email(ctx, &auth.access_token);
    }
    Ok(Config {
        auth: Some(auth),
        ..Config::default()
    })
}

#[cfg(test)]
mod tests;

use super::encode::user_agent;
use builtin::ai_providers::jv::{Jv, parse};
use builtin::ai_providers::support::device_code::{self, Device, GRANT};
use builtin::ai_providers::support::oauth::form_request;
use builtin::ai_providers::support::{bearer, pair, text_field};
use sdk::{Config, Ctx, Form, Tokens};

pub fn user_headers(ctx: &Ctx, token: &str) -> Vec<(String, String)> {
    vec![
        bearer(token),
        pair("accept", "application/vnd.github+json"),
        pair("x-github-api-version", "2022-11-28"),
        pair("user-agent", &user_agent(ctx)),
    ]
}

fn poll(ctx: &Ctx, device_code: &str) -> Form {
    form_request(
        ctx.settings.get("token_url"),
        &[
            ("client_id", ctx.settings.get("client_id")),
            ("device_code", device_code),
            ("grant_type", GRANT),
        ],
    )
}

const DEVICE: Device = Device {
    provider: "GitHub",
    open: &["verification_uri"],
    min_expiry: 0,
    first: |interval| (interval * 6).div_ceil(5),
    slowed: |slowed| slowed.told.unwrap_or(slowed.interval) + 5 * slowed.times,
    poll,
};

fn api_base(ctx: &Ctx, status: u16, body: &str) -> Result<String, String> {
    if [401, 403, 404].contains(&status) {
        return Err("this GitHub account has no Copilot subscription; subscribe or use a token with Copilot access".to_string());
    }
    if status != 200 {
        return Err(format!(
            "GitHub returned HTTP {status} for the Copilot user; try again"
        ));
    }
    let value = parse(body).ok_or("invalid Copilot user response; try again")?;
    let api = value.at("endpoints").text("api").trim_end_matches('/');
    Ok(if api.starts_with("https://") {
        api.to_string()
    } else {
        ctx.settings.get("api").to_string()
    })
}

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let settings = ctx.settings;
    let granted = device_code::sign_in(ctx, &DEVICE)?;
    let token = parse(&granted.body)
        .and_then(|value| text_field(&value, "access_token"))
        .ok_or("GitHub granted the sign-in without a token; sign in again")?;
    let user = ctx
        .http
        .get(settings.get("user_url"), &user_headers(ctx, &token))?;
    let base_url = api_base(ctx, user.status, &user.body)?;
    let auth = Tokens {
        access_token: token,
        ..Tokens::default()
    };
    Ok(Config {
        auth: Some(auth),
        base_url,
        ..Config::default()
    })
}

#[cfg(test)]
mod tests;

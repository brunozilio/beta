use super::Grok;
use builtin::ai_providers::support::device_code::{self, Device, GRANT};
use builtin::ai_providers::support::oauth::{self, Reply, form_request};
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

fn poll(ctx: &Ctx, device_code: &str) -> Form {
    form_request(
        ctx.settings.get("token_url"),
        &[
            ("grant_type", GRANT),
            ("client_id", ctx.settings.get("client_id")),
            ("device_code", device_code),
        ],
    )
}

const DEVICE: Device = Device {
    provider: "xAI",
    open: &["verification_uri_complete", "verification_uri"],
    min_expiry: 60,
    first: |interval| interval,
    slowed: |slowed| slowed.pause + 5,
    poll,
};

impl Session for Grok {
    fn retries_after_refresh(&self, status: u16) -> bool {
        status == 401
    }

    fn refresh(&self, ctx: &Ctx, previous: &Tokens) -> Option<Form> {
        if previous.refresh_token.is_empty() {
            return None;
        }
        Some(form_request(
            ctx.settings.get("token_url"),
            &[
                ("grant_type", "refresh_token"),
                ("client_id", ctx.settings.get("client_id")),
                ("refresh_token", &previous.refresh_token),
            ],
        ))
    }

    fn tokens(&self, _ctx: &Ctx, answer: &TokenAnswer) -> Result<Tokens, String> {
        oauth::standard(&Reply {
            status: answer.status,
            body: answer.body,
            previous: answer.previous,
            email: None,
            now_ms: answer.now_ms,
        })
    }
}

pub fn sign_in(ctx: &Ctx) -> Result<Config, String> {
    let granted = device_code::sign_in(ctx, &DEVICE)?;
    let auth = Grok.tokens(
        ctx,
        &TokenAnswer {
            status: granted.status,
            body: &granted.body,
            previous: None,
            now_ms: ctx.clock.now_ms(),
        },
    )?;
    Ok(Config {
        auth: Some(auth),
        ..Config::default()
    })
}

#[cfg(test)]
mod tests;

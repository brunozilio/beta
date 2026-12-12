use super::flow::post;
use super::oauth::form_request;
use super::{integer, text_field};
use crate::ai_providers::jv::{Jv, parse};
use json::Value;
use sdk::ports::Reply;
use sdk::{Ctx, Form};

pub const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

const MAX_INTERVAL: u64 = 60;

pub struct Slowed {
    pub pause: u64,
    pub interval: u64,
    pub told: Option<u64>,
    pub times: u64,
}

pub struct Device<'a> {
    pub provider: &'a str,
    pub open: &'a [&'a str],
    pub min_expiry: u64,
    pub first: fn(u64) -> u64,
    pub slowed: fn(&Slowed) -> u64,
    pub poll: fn(&Ctx, &str) -> Form,
}

struct DeviceCode {
    device_code: String,
    user_code: String,
    open: String,
    interval: u64,
    expires_in: u64,
}

fn device(flow: &Device, status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || {
        format!(
            "{} refused the device sign-in (HTTP {status}); try again",
            flow.provider
        )
    };
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    let open = flow
        .open
        .iter()
        .find_map(|key| text_field(&value, key))
        .ok_or_else(failed)?;
    if !open.starts_with("https://") {
        return Err(failed());
    }
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        open,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in")
            .unwrap_or(900)
            .max(flow.min_expiry),
    })
}

enum Poll {
    Granted,
    Pending,
    Slow(Option<u64>),
}

fn polled(flow: &Device, status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if status == 200 && text_field(&value, "access_token").is_some() {
        return Ok(Poll::Granted);
    }
    match value.text("error") {
        "authorization_pending" => Ok(Poll::Pending),
        "slow_down" => Ok(Poll::Slow(integer(&value, "interval"))),
        "" => Err(format!(
            "{} sign-in failed (HTTP {status}); try again",
            flow.provider
        )),
        error => Err(text_field(&value, "error_description").unwrap_or_else(|| error.to_string())),
    }
}

fn wait(ctx: &Ctx, flow: &Device, code: &DeviceCode) -> Result<Reply, String> {
    let step = (flow.poll)(ctx, &code.device_code);
    let mut pause = (flow.first)(code.interval);
    let (mut times, mut waited) = (0, 0);
    loop {
        if waited >= code.expires_in {
            return Err(format!(
                "the {} code expired before it was approved; sign in again",
                flow.provider
            ));
        }
        ctx.clock.sleep(pause);
        waited += pause;
        if ctx.callback.cancelled() {
            return Err(format!(
                "the {} sign-in was cancelled; start it again when you are ready",
                flow.provider
            ));
        }
        let Ok(reached) = post(ctx, &step) else {
            continue;
        };
        match polled(flow, reached.status, &reached.body)? {
            Poll::Granted => return Ok(reached),
            Poll::Pending => {}
            Poll::Slow(told) => {
                times += 1;
                let slowed = Slowed {
                    pause,
                    interval: code.interval,
                    told,
                    times,
                };
                pause = (flow.slowed)(&slowed).min(MAX_INTERVAL);
            }
        }
    }
}

pub fn sign_in(ctx: &Ctx, flow: &Device) -> Result<Reply, String> {
    let start = form_request(
        ctx.settings.get("device_code_url"),
        &[
            ("client_id", ctx.settings.get("client_id")),
            ("scope", ctx.settings.get("scopes")),
        ],
    );
    let reached = post(ctx, &start)?;
    let code = device(flow, reached.status, &reached.body)?;
    ctx.browser.open(&code.open, Some(&code.user_code))?;
    wait(ctx, flow, &code)
}

#[cfg(test)]
mod tests;

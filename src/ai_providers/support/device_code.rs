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
mod tests {
    use super::{Device, GRANT, Slowed, sign_in};
    use crate::ai_providers::support::host::{Env, FakeHost};
    use crate::ai_providers::support::oauth::form_request;
    use sdk::ports::Reply;
    use sdk::{Ctx, Form, Setting};

    const SCHEMA: [Setting; 4] = [
        Setting {
            key: "device_code_url",
            default: "https://id.test/device",
        },
        Setting {
            key: "token_url",
            default: "https://id.test/token",
        },
        Setting {
            key: "client_id",
            default: "c1",
        },
        Setting {
            key: "scopes",
            default: "read",
        },
    ];

    fn poll(ctx: &Ctx, device_code: &str) -> Form {
        form_request(
            ctx.settings.get("token_url"),
            &[("device_code", device_code), ("grant_type", GRANT)],
        )
    }

    fn told(slowed: &Slowed) -> u64 {
        slowed.told.unwrap_or(slowed.interval) + slowed.times
    }

    const FLOW: Device = Device {
        provider: "Test",
        open: &["verification_uri_complete", "verification_uri"],
        min_expiry: 20,
        first: |interval| interval * 2,
        slowed: told,
        poll,
    };

    fn run(replies: &[(u16, &str)]) -> (Result<Reply, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let env = Env::new(&SCHEMA, host);
        (sign_in(&env.ctx(), &FLOW), env)
    }

    fn start(expires_in: u64) -> String {
        format!(
            r#"{{"device_code":"dc","user_code":"U-1","verification_uri":"https://id.test/d","verification_uri_complete":"https://id.test/d?c=U-1","interval":3,"expires_in":{expires_in}}}"#
        )
    }

    #[test]
    fn the_flow_opens_the_complete_address_paces_as_told_and_returns_the_granted_reply() {
        let (reply, env) = run(&[
            (200, &start(900)),
            (400, r#"{"error":"authorization_pending"}"#),
            (400, r#"{"error":"slow_down","interval":70}"#),
            (400, r#"{"error":"slow_down"}"#),
            (200, r#"{"access_token":"at"}"#),
        ]);
        let reply = reply.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(reply.body, r#"{"access_token":"at"}"#);
        assert_eq!(*env.host.waits.borrow(), vec![6, 6, 60, 5]);
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://id.test/d?c=U-1".to_string(),
                Some("U-1".to_string())
            )]
        );
        let sent = env.host.sent.borrow();
        assert_eq!(sent[0].url, "https://id.test/device");
        assert_eq!(sent[0].body, "client_id=c1&scope=read");
        assert!(sent[1].body.starts_with("device_code=dc&grant_type="));
    }

    #[test]
    fn a_cancelled_sign_in_stops_polling_after_the_pause_it_was_in() {
        let host = FakeHost::default()
            .reply(200, &start(900))
            .reply(200, r#"{"access_token":"at"}"#);
        host.stopped
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let env = Env::new(&SCHEMA, host);
        let error = sign_in(&env.ctx(), &FLOW).err().unwrap_or_default();
        assert!(error.contains("Test sign-in was cancelled"));
        assert_eq!(*env.host.waits.borrow(), vec![6]);
        assert_eq!(env.host.sent.borrow().len(), 1);
    }

    #[test]
    fn an_insecure_address_a_refusal_or_an_expired_code_ends_the_flow() {
        let insecure = r#"{"device_code":"d","user_code":"u","verification_uri":"http://x"}"#;
        let (error, env) = run(&[(200, insecure)]);
        assert!(error.is_err_and(|e| e.contains("Test refused")));
        assert!(env.host.opened.borrow().is_empty());
        let denied = r#"{"error":"access_denied","error_description":"denied"}"#;
        assert_eq!(
            run(&[(200, &start(900)), (400, denied)]).0.err().as_deref(),
            Some("denied")
        );
        let pending = (400, r#"{"error":"authorization_pending"}"#);
        let (expired, env) = run(&[(200, &start(5)), pending, pending, pending, pending]);
        assert!(expired.is_err_and(|e| e.contains("Test code expired")));
        assert_eq!(*env.host.waits.borrow(), vec![6, 6, 6, 6]);
        let blank = run(&[(200, &start(900)), (500, "")]).0;
        assert!(blank.is_err_and(|e| e.contains("Test sign-in failed (HTTP 500)")));
    }
}

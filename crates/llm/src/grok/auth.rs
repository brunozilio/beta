use super::Grok;
use crate::jv::{Jv, parse};
use crate::support::flow::post;
use crate::support::oauth::{self, Reply, form, form_request};
use crate::support::{integer, text_field};
use json::Value;
use sdk::{Config, Ctx, Form, Session, TokenAnswer, Tokens};

const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

const MAX_INTERVAL: u64 = 60;

struct DeviceCode {
    device_code: String,
    user_code: String,
    open: String,
    interval: u64,
    expires_in: u64,
}

fn device(status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || format!("xAI refused the device sign-in (HTTP {status}); try again");
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    let open = text_field(&value, "verification_uri_complete")
        .or_else(|| text_field(&value, "verification_uri"))
        .ok_or_else(failed)?;
    if !open.starts_with("https://") {
        return Err(failed());
    }
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        open,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in").unwrap_or(900).max(60),
    })
}

enum Poll {
    Granted,
    Pending,
    Slow,
}

fn polled(status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if status == 200 && text_field(&value, "access_token").is_some() {
        return Ok(Poll::Granted);
    }
    match value.at("error").as_str() {
        Some("authorization_pending") => Ok(Poll::Pending),
        Some("slow_down") => Ok(Poll::Slow),
        Some(error) => Err(text_field(&value, "error_description").unwrap_or(error.to_string())),
        None => Err(format!("xAI sign-in failed (HTTP {status}); try again")),
    }
}

fn wait(ctx: &Ctx, code: &DeviceCode) -> Result<(u16, String), String> {
    let step = Form {
        url: ctx.settings.get("token_url").to_string(),
        content_type: "application/x-www-form-urlencoded",
        body: form(&[
            ("grant_type", GRANT),
            ("client_id", ctx.settings.get("client_id")),
            ("device_code", &code.device_code),
        ]),
    };
    let (mut pause, mut waited) = (code.interval, 0);
    loop {
        if waited >= code.expires_in {
            return Err("the xAI code expired before it was approved; sign in again".to_string());
        }
        ctx.clock.sleep(pause);
        waited += pause;
        let Ok(reached) = post(ctx, &step) else {
            continue;
        };
        match polled(reached.status, &reached.body)? {
            Poll::Granted => return Ok((reached.status, reached.body)),
            Poll::Pending => {}
            Poll::Slow => pause = (pause + 5).min(MAX_INTERVAL),
        }
    }
}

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
    let start = Form {
        url: ctx.settings.get("device_code_url").to_string(),
        content_type: "application/x-www-form-urlencoded",
        body: form(&[
            ("client_id", ctx.settings.get("client_id")),
            ("scope", ctx.settings.get("scopes")),
        ]),
    };
    let reached = post(ctx, &start)?;
    let code = device(reached.status, &reached.body)?;
    ctx.browser.open(&code.open, Some(&code.user_code))?;
    let (status, body) = wait(ctx, &code)?;
    let auth = Grok.tokens(
        ctx,
        &TokenAnswer {
            status,
            body: &body,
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
mod tests {
    use crate::grok::Grok;
    use crate::support::host::{Env, FakeHost};
    use sdk::{Config, Provider, Session, TokenAnswer, Tokens};

    const CLIENT: &str = "b1a00492-073a-47ea-816f-4c329264a828";
    const CODE: &str = "https://auth.x.ai/oauth2/device/code";
    const TOKEN: &str = "https://auth.x.ai/oauth2/token";

    fn code(interval: u32, expires_in: u32) -> String {
        format!(
            r#"{{"device_code":"dc","user_code":"AB-12","verification_uri":"https://accounts.x.ai/device","verification_uri_complete":"https://accounts.x.ai/device?code=AB-12","interval":{interval},"expires_in":{expires_in}}}"#
        )
    }

    const GRANTED: &str = r#"{"access_token":"at","refresh_token":"rt","expires_in":21600}"#;

    fn pending() -> (u16, &'static str) {
        (400, r#"{"error":"authorization_pending"}"#)
    }

    fn slow() -> (u16, &'static str) {
        (400, r#"{"error":"slow_down"}"#)
    }

    fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let env = Env::new(Grok.settings(), host);
        (Grok.sign_in(&env.ctx()), env)
    }

    #[test]
    fn a_refresh_is_a_form_to_the_xai_token_endpoint_and_a_rotated_token_replaces_the_old() {
        let env = Env::new(Grok.settings(), FakeHost::default());
        let previous = Tokens {
            access_token: "old".to_string(),
            refresh_token: "r0".to_string(),
            ..Tokens::default()
        };
        let form = Grok
            .refresh(&env.ctx(), &previous)
            .unwrap_or_else(|| panic!("no form"));
        assert_eq!(form.url, TOKEN);
        assert_eq!(form.content_type, "application/x-www-form-urlencoded");
        assert!(form.body.contains("grant_type=refresh_token"));
        assert!(form.body.contains("refresh_token=r0"));
        assert!(form.body.contains(&format!("client_id={CLIENT}")));
        let fresh = Grok
            .tokens(
                &env.ctx(),
                &TokenAnswer {
                    status: 200,
                    body: r#"{"access_token":"new","refresh_token":"r1","expires_in":21600}"#,
                    previous: Some(&previous),
                    now_ms: 0,
                },
            )
            .unwrap_or_default();
        assert_eq!(
            (fresh.access_token.as_str(), fresh.refresh_token.as_str()),
            ("new", "r1")
        );
        let refused = Grok.tokens(
            &env.ctx(),
            &TokenAnswer {
                status: 400,
                body: "{}",
                previous: Some(&previous),
                now_ms: 0,
            },
        );
        assert!(refused.is_err());
        assert!(Grok.refresh(&env.ctx(), &Tokens::default()).is_none());
    }

    #[test]
    fn the_device_flow_waits_for_approval_and_keeps_both_tokens() {
        let start = code(5, 600);
        let (config, env) = signed(&[(200, &start), pending(), slow(), (200, GRANTED)]);
        let auth = config
            .unwrap_or_else(|e| panic!("{e}"))
            .auth
            .unwrap_or_default();
        assert_eq!(
            (auth.access_token.as_str(), auth.refresh_token.as_str()),
            ("at", "rt")
        );
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://accounts.x.ai/device?code=AB-12".to_string(),
                Some("AB-12".to_string())
            )]
        );
        assert_eq!(*env.host.waits.borrow(), vec![5, 5, 10]);
        let urls: Vec<String> = env
            .host
            .sent
            .borrow()
            .iter()
            .map(|s| s.url.clone())
            .collect();
        assert_eq!(urls, vec![CODE, TOKEN, TOKEN, TOKEN]);
    }

    #[test]
    fn the_code_is_asked_for_with_the_grok_scopes_and_polled_with_the_device_grant() {
        let start = code(5, 600);
        let (config, env) = signed(&[(200, &start), (200, GRANTED)]);
        assert!(config.is_ok());
        let sent = env.host.sent.borrow();
        assert!(
            sent[0]
                .body
                .starts_with(&format!("client_id={CLIENT}&scope="))
        );
        assert!(sent[0].body.contains("api%3Aaccess"));
        assert!(
            sent[1]
                .body
                .starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
        );
    }

    #[test]
    fn the_slow_down_pause_is_capped_and_a_bad_start_never_opens_a_browser() {
        let start = code(58, 600);
        let (config, env) = signed(&[(200, &start), slow(), (200, GRANTED)]);
        assert!(config.is_ok());
        assert_eq!(*env.host.waits.borrow(), vec![58, 60]);
        let (refused, _) = signed(&[(400, &code(5, 600))]);
        assert!(refused.is_err());
        let insecure = r#"{"device_code":"d","user_code":"u","verification_uri":"http://x"}"#;
        let (error, env) = signed(&[(200, insecure)]);
        assert!(error.is_err());
        assert!(env.host.opened.borrow().is_empty());
    }

    #[test]
    fn a_refused_or_expired_code_ends_the_sign_in() {
        let start = code(5, 600);
        let (denied, _) = signed(&[
            (200, &start),
            (
                400,
                r#"{"error":"access_denied","error_description":"denied"}"#,
            ),
        ]);
        assert_eq!(denied.err().as_deref(), Some("denied"));
        let short = code(5, 60);
        let mut replies = vec![(200, short.as_str())];
        replies.extend((0..12).map(|_| pending()));
        let (expired, _) = signed(&replies);
        assert!(expired.err().is_some_and(|error| error.contains("expired")));
    }
}

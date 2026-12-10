use super::encode::user_agent;
use crate::jv::{Jv, parse};
use crate::support::oauth::form;
use crate::support::{bearer, integer, pair, text_field};
use json::Value;
use sdk::{Config, Ctx, Tokens};

const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const MAX_INTERVAL: u64 = 60;

pub fn user_headers(ctx: &Ctx, token: &str) -> Vec<(String, String)> {
    vec![
        bearer(token),
        pair("accept", "application/vnd.github+json"),
        pair("x-github-api-version", "2022-11-28"),
        pair("user-agent", &user_agent(ctx)),
    ]
}

struct DeviceCode {
    device_code: String,
    user_code: String,
    verification_uri: String,
    interval: u64,
    expires_in: u64,
}

fn device(status: u16, body: &str) -> Result<DeviceCode, String> {
    let failed = || format!("GitHub refused the device sign-in (HTTP {status}); try again");
    if status != 200 {
        return Err(failed());
    }
    let value = parse(body).ok_or_else(failed)?;
    Ok(DeviceCode {
        device_code: text_field(&value, "device_code").ok_or_else(failed)?,
        user_code: text_field(&value, "user_code").ok_or_else(failed)?,
        verification_uri: text_field(&value, "verification_uri").ok_or_else(failed)?,
        interval: integer(&value, "interval").unwrap_or(5).max(1),
        expires_in: integer(&value, "expires_in").unwrap_or(900),
    })
}

enum Poll {
    Token(String),
    Pending,
    Slow(Option<u64>),
}

fn polled(status: u16, body: &str) -> Result<Poll, String> {
    let value = parse(body).unwrap_or(Value::Null);
    if let Some(token) = text_field(&value, "access_token") {
        return Ok(Poll::Token(token));
    }
    match value.text("error") {
        "authorization_pending" => Ok(Poll::Pending),
        "slow_down" => Ok(Poll::Slow(integer(&value, "interval"))),
        "" => Err(format!("GitHub sign-in failed (HTTP {status}); try again")),
        error => Err(text_field(&value, "error_description").unwrap_or_else(|| error.to_string())),
    }
}

fn wait(ctx: &Ctx, code: &DeviceCode) -> Result<String, String> {
    let body = form(&[
        ("client_id", ctx.settings.get("client_id")),
        ("device_code", &code.device_code),
        ("grant_type", GRANT),
    ]);
    let headers = vec![
        pair("content-type", "application/x-www-form-urlencoded"),
        pair("accept", "application/json"),
    ];
    let mut pause = (code.interval * 6).div_ceil(5);
    let (mut slowed, mut waited) = (0, 0);
    loop {
        if waited >= code.expires_in {
            return Err(
                "the GitHub code expired before it was approved; sign in again".to_string(),
            );
        }
        ctx.clock.sleep(pause);
        waited += pause;
        let Ok(reached) = ctx
            .http
            .post(ctx.settings.get("token_url"), &headers, &body)
        else {
            continue;
        };
        match polled(reached.status, &reached.body)? {
            Poll::Token(token) => return Ok(token),
            Poll::Pending => {}
            Poll::Slow(interval) => {
                slowed += 1;
                pause = (interval.unwrap_or(code.interval) + 5 * slowed).min(MAX_INTERVAL);
            }
        }
    }
}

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
    let headers = vec![
        pair("content-type", "application/x-www-form-urlencoded"),
        pair("accept", "application/json"),
    ];
    let body = form(&[
        ("client_id", settings.get("client_id")),
        ("scope", settings.get("scopes")),
    ]);
    let reached = ctx
        .http
        .post(settings.get("device_code_url"), &headers, &body)?;
    let code = device(reached.status, &reached.body)?;
    ctx.browser
        .open(&code.verification_uri, Some(&code.user_code))?;
    let token = wait(ctx, &code)?;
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
mod tests {
    use crate::copilot::Copilot;
    use crate::support::host::{Env, FakeHost};
    use sdk::{Config, Provider};

    fn code(interval: u64, expires: u64) -> String {
        format!(
            r#"{{"device_code":"dc","user_code":"AB12-CD34","verification_uri":"https://github.com/login/device","interval":{interval},"expires_in":{expires}}}"#
        )
    }

    fn signed(replies: &[(u16, &str)]) -> (Result<Config, String>, Env) {
        let host = replies
            .iter()
            .fold(FakeHost::default(), |host, (status, body)| {
                host.reply(*status, body)
            });
        let env = Env::new(Copilot.settings(), host);
        (Copilot.sign_in(&env.ctx()), env)
    }

    #[test]
    fn the_device_flow_waits_for_approval_and_finds_the_account_api() {
        let (config, env) = signed(&[
            (200, &code(5, 900)),
            (200, r#"{"error":"authorization_pending"}"#),
            (200, r#"{"error":"slow_down","interval":10}"#),
            (200, r#"{"access_token":"gho_new","token_type":"bearer"}"#),
            (
                200,
                r#"{"login":"u","endpoints":{"api":"https://api.individual.githubcopilot.com"}}"#,
            ),
        ]);
        let config = config.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            *env.host.opened.borrow(),
            vec![(
                "https://github.com/login/device".to_string(),
                Some("AB12-CD34".to_string())
            )]
        );
        assert_eq!(*env.host.waits.borrow(), vec![6, 6, 15]);
        assert_eq!(
            (config.access_token(), config.base_url.as_str()),
            ("gho_new", "https://api.individual.githubcopilot.com")
        );
        let sent = env.host.sent.borrow();
        assert_eq!(
            sent[0].body,
            "client_id=Ov23ctDVkRmgkPke0Mmm&scope=read%3Auser"
        );
        assert!(
            sent[1]
                .body
                .ends_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code")
        );
        assert_eq!(
            (sent[4].method, sent[4].url.as_str()),
            ("GET", "https://api.github.com/copilot_internal/user")
        );
    }

    #[test]
    fn pacing_follows_the_copilot_cli() {
        let (config, env) = signed(&[
            (200, &code(5, 900)),
            (200, r#"{"error":"slow_down","interval":10}"#),
            (200, r#"{"error":"slow_down"}"#),
            (200, r#"{"error":"slow_down","interval":58}"#),
            (200, r#"{"access_token":"gho_1"}"#),
            (200, r#"{"login":"u"}"#),
        ]);
        assert!(config.is_ok());
        assert_eq!(*env.host.waits.borrow(), vec![6, 15, 15, 60]);
    }

    #[test]
    fn a_refused_or_expired_code_ends_the_sign_in_and_a_bad_answer_is_an_error() {
        let denied = signed(&[
            (200, &code(5, 10)),
            (
                200,
                r#"{"error":"access_denied","error_description":"denied"}"#,
            ),
        ])
        .0;
        assert!(denied.is_err_and(|error| error.contains("denied")));
        let pending = (200, r#"{"error":"authorization_pending"}"#);
        let expired = signed(&[(200, &code(5, 10)), pending, pending]).0;
        assert!(expired.is_err_and(|error| error.contains("expired")));
        assert!(signed(&[(400, &code(5, 899))]).0.is_err());
        assert!(signed(&[(200, "{}")]).0.is_err());
        assert!(signed(&[(200, &code(5, 900)), (500, "")]).0.is_err());
    }

    #[test]
    fn the_api_base_comes_from_the_copilot_user() {
        let base = |user: (u16, &str)| {
            signed(&[
                (200, &code(5, 900)),
                (200, r#"{"access_token":"gho_1"}"#),
                user,
            ])
            .0
            .map(|config| config.base_url)
        };
        assert_eq!(
            base((
                200,
                r#"{"endpoints":{"api":"https://api.business.githubcopilot.com/"}}"#
            )),
            Ok("https://api.business.githubcopilot.com".to_string())
        );
        assert_eq!(
            base((200, r#"{"login":"u"}"#)),
            Ok("https://api.githubcopilot.com".to_string())
        );
        assert_eq!(
            base((200, r#"{"endpoints":{"api":"http://evil"}}"#)),
            Ok("https://api.githubcopilot.com".to_string())
        );
        assert!(base((404, "")).is_err_and(|error| error.contains("no Copilot subscription")));
    }
}

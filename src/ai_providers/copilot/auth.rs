use super::encode::user_agent;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::support::device_code::{self, Device, GRANT};
use crate::ai_providers::support::oauth::form_request;
use crate::ai_providers::support::{bearer, pair, text_field};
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
mod tests {
    use crate::ai_providers::copilot::Copilot;
    use crate::ai_providers::support::host::{Env, FakeHost};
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

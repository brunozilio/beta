use crate::ai_providers::kiro::Kiro;
use crate::ai_providers::support::host::{Env, FakeHost};
use json::Value;
use sdk::{Config, Provider, Session, TokenAnswer, Tokens};

pub const ARN: &str = "arn:aws:codewhisperer:eu-central-1:699475941385:profile/EHGA3GRVQMUK";

pub const EAST: &str = "arn:aws:codewhisperer:us-east-1:699475941385:profile/EHGA3GRVQMUK";

pub const NOW: i64 = 1_795_000_000_000;

pub const SIGNED_ARN: &str = "arn:aws:codewhisperer:us-east-1:111122223333:profile/ABCDEF";

pub const ORGANIZATION: &str = "login_option=awsidc&issuer_url=https%3A%2F%2Facme.awsapps.com%2Fstart&idc_region=eu-west-1&state=r2x32";

pub const REGISTERED: &str = r#"{"clientId":"cid","clientSecret":"secret"}"#;

pub fn env() -> Env {
    Env::new(Kiro.settings(), FakeHost::default())
}

pub fn signed_in(arn: &str) -> Config {
    Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            account_id: arn.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

pub fn json_of(text: &str) -> Value {
    json::parse(text).unwrap_or(Value::Null)
}

pub fn answer(status: u16, body: &str, previous: Option<&Tokens>) -> Result<Tokens, String> {
    Kiro.tokens(
        &env().ctx(),
        &TokenAnswer {
            status,
            body,
            previous,
            now_ms: NOW,
        },
    )
}

pub fn signed(replies: &[(u16, &str)], visits: &[(&str, &str)]) -> (Result<Config, String>, Env) {
    let host = replies
        .iter()
        .fold(FakeHost::default(), |host, (status, body)| {
            host.reply(*status, body)
        });
    let host = visits
        .iter()
        .fold(host, |host, (path, query)| host.visit(path, query));
    let env = Env::new(Kiro.settings(), host);
    (Kiro.sign_in(&env.ctx()), env)
}

pub fn auth_of(config: Result<Config, String>) -> Tokens {
    config
        .unwrap_or_else(|e| panic!("{e}"))
        .auth
        .unwrap_or_default()
}

pub fn organization(visit: &str) -> (Result<Config, String>, Env) {
    let tokens = r#"{"accessToken":"a","refreshToken":"r","expiresIn":900}"#;
    let profiles = format!(r#"{{"profiles":[{{"arn":"{SIGNED_ARN}","profileName":"Acme"}}]}}"#);
    signed(
        &[
            (200, REGISTERED),
            (200, tokens),
            (403, ""),
            (200, &profiles),
        ],
        &[
            ("/signin/callback", visit),
            ("/oauth/callback", "code=org-code&state=r4x32"),
        ],
    )
}

use crate::ai_providers::antigravity::Antigravity;
use crate::ai_providers::support::host::{Env, FakeHost};
use sdk::{Config, Provider, Tokens};

pub const SECRET: &str = "test-secret";

pub fn env_with(host: FakeHost) -> Env {
    let mut env = Env::new(Antigravity.settings(), host);
    env.settings = std::mem::take(&mut env.settings).with("client_secret", SECRET);
    env
}

pub fn env() -> Env {
    env_with(FakeHost::default())
}

pub fn signed_in() -> Config {
    Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            account_id: "proj-1".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

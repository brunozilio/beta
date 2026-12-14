use sdk::{Config, Tokens};

pub fn signed_in() -> Config {
    Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

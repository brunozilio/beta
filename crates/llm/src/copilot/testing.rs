use sdk::{Config, Tokens};

pub fn signed_config() -> Config {
    Config {
        auth: Some(Tokens {
            access_token: "gho_x".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    }
}

pub fn levels(each: &[&str]) -> Vec<String> {
    each.iter().map(|level| (*level).to_string()).collect()
}

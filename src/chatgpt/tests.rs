use super::Chatgpt;
use builtin::ai_providers::support::host::{keyed, subscription};
use sdk::{Config, Provider, Tokens};

#[test]
fn the_account_id_is_required() {
    let without = Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    assert!(Chatgpt.check(&without).is_err());
    assert!(Chatgpt.check(&subscription()).is_ok());
    assert!(Chatgpt.check(&keyed("sk-proj-1")).is_ok());
}

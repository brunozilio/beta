use super::Copilot;
use sdk::{Config, Provider, Tokens};

#[test]
fn a_classic_token_is_refused_and_a_fine_grained_one_is_taken() {
    let token = |text: &str| Config {
        auth: Some(Tokens {
            access_token: text.to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    assert!(Copilot.check(&token("gho_abc")).is_ok());
    assert!(Copilot.check(&token("ghp_classic")).is_err());
    assert!(Copilot.check(&token("")).is_err());
    assert!(Copilot.check(&token("a b")).is_err());
}

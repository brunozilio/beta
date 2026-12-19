use super::Grok;
use super::testing::signed_in;
use builtin::ai_providers::support::host::keyed;
use sdk::{Config, Provider, Tokens};

#[test]
fn the_subscription_needs_both_tokens_and_a_key_is_enough() {
    let only_access = Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    assert!(Grok.check(&signed_in()).is_ok());
    assert!(Grok.check(&only_access).is_err());
    assert!(Grok.check(&keyed("xai-1")).is_ok());
}

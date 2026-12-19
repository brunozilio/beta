use crate::claude::Claude;
use crate::claude::testing::env;
use builtin::ai_providers::support::host::{keyed, subscription};
use builtin::signin::TOKEN_VARIABLE;
use sdk::{Config, Provider, Tokens};

#[test]
fn it_needs_both_tokens() {
    let only_access = Config {
        auth: Some(Tokens {
            access_token: "a".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    assert!(Claude.check(&only_access).is_err());
    assert!(Claude.check(&subscription()).is_ok());
    assert!(Claude.check(&keyed("sk-ant-api03-1")).is_ok());
}

#[test]
fn a_token_lent_by_the_claude_code_variable_is_sent_like_a_stored_sign_in() {
    let env = env();
    assert_eq!(env.settings.get(TOKEN_VARIABLE), "CLAUDE_CODE_OAUTH_TOKEN");
    let lent = Config {
        auth: Some(Tokens {
            access_token: "sk-ant-oat01-lent".to_string(),
            ..Tokens::default()
        }),
        ..Config::default()
    };
    let mut stored = subscription();
    if let Some(auth) = stored.auth.as_mut() {
        auth.access_token = "sk-ant-oat01-lent".to_string();
    }
    let ctx = env.ctx();
    assert_eq!(Claude.headers(&ctx, &lent), Claude.headers(&ctx, &stored));
    assert!(Claude.headers(&ctx, &lent).contains(&(
        "authorization".to_string(),
        "Bearer sk-ant-oat01-lent".to_string()
    )));
}

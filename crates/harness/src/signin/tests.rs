use super::{export, lent, variable};
use crate::codec::config_from;
use sdk::ports::Vault;
use testkit::{Memory, Shelf};

#[test]
fn the_variable_is_named_after_the_program_and_the_provider() {
    let expected = sys::brand::variable("SIGN_IN_GITHUB_COPILOT");
    assert_eq!(variable("github-copilot"), expected);
}

#[test]
fn an_exported_sign_in_is_lent_back_whole_with_its_client_and_account() {
    let shelf = Shelf::default();
    let config = json::parse(r#"{"providers":{"kiro":{"base_url":"https://q.test"}}}"#).unwrap();
    let grant = r#"{"api_key":"","auth":{"access_token":"a","refresh_token":"r","account_id":"arn","client":{"client_id":"c","region":"eu-central-1"}}}"#;
    shelf
        .put("provider:kiro", Some(&json::parse(grant).unwrap()))
        .unwrap();
    let exported = export(Some(&config), &shelf, "kiro").unwrap();
    let env = Memory::default();
    env.set_var(&variable("kiro"), &exported);
    let config = lent(&env, "kiro").unwrap().unwrap();
    assert_eq!(config, config_from(&json::parse(&exported).unwrap()));
    assert_eq!(config.base_url, "https://q.test");
    let auth = config.auth.unwrap_or_default();
    assert_eq!(
        (auth.refresh_token.as_str(), auth.account_id.as_str()),
        ("r", "arn")
    );
    assert!(auth.client.is_some());
}

#[test]
fn a_provider_not_connected_has_nothing_to_export() {
    let shelf = Shelf::default();
    let refused = export(None, &shelf, "grok").unwrap_err();
    assert!(refused.contains("/connect grok"), "{refused}");
}

#[test]
fn an_empty_variable_lends_nothing_and_one_that_is_no_sign_in_says_how_to_fix_it() {
    let env = Memory::default();
    assert_eq!(lent(&env, "grok"), Ok(None));
    env.set_var(&variable("grok"), "  ");
    assert_eq!(lent(&env, "grok"), Ok(None));
    for wrong in ["not json", r#"{"base_url":"x"}"#] {
        env.set_var(&variable("grok"), wrong);
        let refused = lent(&env, "grok").unwrap_err();
        assert!(refused.contains("sign-in grok"), "{refused}");
    }
}

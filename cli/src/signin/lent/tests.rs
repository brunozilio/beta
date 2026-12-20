use super::{lent, lent_config, variable};
use crate::signin::codec::config_from;
use crate::signin::export;
use sdk::ports::Vault;
use sdk::{Setting, Settings};
use testkit::{Memory, Shelf};

fn named(key: &'static str, variable: &'static str) -> Settings {
    Settings::from_defaults(&[Setting {
        key,
        default: variable,
    }])
}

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
    let config = lent(&env, "kiro", &Settings::default()).unwrap().unwrap();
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
    assert!(refused.contains("/provider grok"), "{refused}");
}

#[test]
fn an_empty_variable_lends_nothing_and_one_that_is_no_sign_in_says_how_to_fix_it() {
    let env = Memory::default();
    let none = Settings::default();
    assert_eq!(lent(&env, "grok", &none), Ok(None));
    env.set_var(&variable("grok"), "  ");
    assert_eq!(lent(&env, "grok", &none), Ok(None));
    for wrong in ["not json", r#"{"base_url":"x"}"#] {
        env.set_var(&variable("grok"), wrong);
        let refused = lent(&env, "grok", &none).unwrap_err();
        assert!(refused.contains("sign-in grok"), "{refused}");
    }
}

#[test]
fn a_key_or_token_variable_named_by_the_settings_lends_a_sign_in_and_an_empty_one_nothing() {
    let env = Memory::default();
    let token = named("token_variable", "LISTED_TOKEN");
    assert_eq!(lent(&env, "listed", &token), Ok(None));
    env.set_var("LISTED_TOKEN", " ");
    assert_eq!(lent(&env, "listed", &token), Ok(None));
    env.set_var("LISTED_TOKEN", "tok");
    let config = lent(&env, "listed", &token).unwrap().unwrap();
    assert_eq!(config.auth.unwrap_or_default().access_token, "tok");
    env.set_var("LISTED_KEY", "sk");
    let config = lent(&env, "listed", &named("key_variable", "LISTED_KEY"));
    assert_eq!(config.unwrap().unwrap().api_key, "sk");
}

#[test]
fn a_lent_key_becomes_the_api_key_at_the_lent_address() {
    let config = lent_config(Some("sk".into()), None, "https://api.test/v1/");
    assert_eq!(config.api_key, "sk");
    assert_eq!(config.base_url, "https://api.test/v1");
    assert!(config.auth.is_none());
}

#[test]
fn a_lent_token_becomes_the_access_token_of_a_sign_in() {
    let config = lent_config(None, Some("token".into()), "");
    let auth = config.auth.unwrap_or_default();
    assert_eq!(auth.access_token, "token");
    assert!(config.api_key.is_empty() && config.base_url.is_empty());
}

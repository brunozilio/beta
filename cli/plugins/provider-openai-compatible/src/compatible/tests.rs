use super::Compatible;
use builtin::ai_providers::support::host::{Env, FakeHost, keyed};
use sdk::{Access, Config, Provider};

#[test]
fn it_connects_only_with_an_api_key() {
    assert_eq!(Compatible.info().access, Access::Key);
    assert!(Compatible.check(&keyed("sk-1")).is_ok());
    let error = Compatible
        .check(&Config::default())
        .err()
        .unwrap_or_default();
    assert!(error.contains("/connect compatible key"), "{error}");
}

#[test]
fn the_models_are_listed_from_the_configured_address_with_the_key() {
    let env = Env::new(Compatible.settings(), FakeHost::default());
    let call = Compatible.catalog(&env.ctx(), &keyed("sk-1"), "").unwrap();
    let call = call.unwrap_or_else(|| panic!("no catalog call"));
    assert_eq!(call.url, "https://api.openai.com/v1/models");
    assert!(
        call.headers
            .contains(&("authorization".to_string(), "Bearer sk-1".to_string()))
    );
}

#[test]
fn an_address_without_a_key_connects_and_sends_no_authorization() {
    let open = Config {
        base_url: "http://localhost:11434/v1".to_string(),
        ..Config::default()
    };
    assert!(Compatible.check(&open).is_ok());
    let env = Env::new(Compatible.settings(), FakeHost::default());
    let call = Compatible.catalog(&env.ctx(), &open, "").unwrap();
    let call = call.unwrap_or_else(|| panic!("no catalog call"));
    assert_eq!(call.url, "http://localhost:11434/v1/models");
    assert!(!call.headers.iter().any(|(name, _)| name == "authorization"));
}

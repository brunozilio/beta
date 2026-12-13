use super::lent_config;
use sdk::Access;

#[test]
fn a_key_provider_takes_the_lent_token_as_its_key_at_the_lent_address() {
    let config = lent_config(Access::Key, "sk".into(), "https://api.test/v1/".into());
    assert_eq!(config.api_key, "sk");
    assert_eq!(config.base_url, "https://api.test/v1");
    assert!(config.auth.is_none());
}

#[test]
fn a_signed_in_provider_takes_the_lent_token_as_its_access_token() {
    let config = lent_config(Access::Browser, "token".into(), String::new());
    let auth = config.auth.unwrap_or_default();
    assert_eq!(auth.access_token, "token");
    assert!(config.api_key.is_empty() && config.base_url.is_empty());
}

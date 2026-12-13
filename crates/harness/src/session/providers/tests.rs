use super::lent_config;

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

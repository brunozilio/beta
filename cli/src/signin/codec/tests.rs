use super::{config_from, config_json, secret_json, with_secret};
use sdk::{Config, Tokens};

#[test]
fn a_provider_config_survives_saving_and_loading() {
    let config = Config {
        api_key: "k".to_string(),
        base_url: String::new(),
        method: "oauth".to_string(),
        auth: Some(Tokens {
            access_token: "a".to_string(),
            refresh_token: "r".to_string(),
            account_id: "id".to_string(),
            expires_at: Some("2027-01-01".to_string()),
            email: None,
            subject: None,
            client: Some(json::parse(r#"{"id":"c"}"#).unwrap()),
        }),
    };
    let public = config_json(&config).to_json();
    assert!(
        !public.contains("\"a\"") && !public.contains("\"k\""),
        "{public}"
    );
    let secret = secret_json(&config).unwrap();
    let loaded = config_from(&json::parse(&public).unwrap());
    assert_eq!(with_secret(loaded, &secret), config);
    assert_eq!(config_from(&json::parse("{}").unwrap()), Config::default());
    assert_eq!(secret_json(&Config::default()), None);
}

use json::Value;
use sdk::{Config, Tokens};

pub fn object(fields: Vec<(&str, Value)>) -> Value {
    let named = |(name, value): (&str, Value)| (name.to_string(), value);
    Value::Object(fields.into_iter().map(named).collect())
}

pub fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn maybe(text: Option<&String>) -> Value {
    text.map_or(Value::Null, |text| string(text))
}

pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn owned(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn tokens_json(tokens: &Tokens) -> Value {
    object(vec![
        ("access_token", string(&tokens.access_token)),
        ("refresh_token", string(&tokens.refresh_token)),
        ("account_id", string(&tokens.account_id)),
        ("expires_at", maybe(tokens.expires_at.as_ref())),
        ("email", maybe(tokens.email.as_ref())),
        ("subject", maybe(tokens.subject.as_ref())),
        ("client", tokens.client.clone().unwrap_or(Value::Null)),
    ])
}

fn tokens_from(value: &Value) -> Tokens {
    Tokens {
        access_token: text(value, "access_token").to_string(),
        refresh_token: text(value, "refresh_token").to_string(),
        account_id: text(value, "account_id").to_string(),
        expires_at: owned(value, "expires_at"),
        email: owned(value, "email"),
        subject: owned(value, "subject"),
        client: value
            .get("client")
            .filter(|client| **client != Value::Null)
            .cloned(),
    }
}

pub fn config_json(config: &Config) -> Value {
    object(vec![
        ("api_key", string(&config.api_key)),
        ("base_url", string(&config.base_url)),
        ("method", string(&config.method)),
        (
            "auth",
            config.auth.as_ref().map_or(Value::Null, tokens_json),
        ),
    ])
}

pub fn config_from(value: &Value) -> Config {
    let auth = value.get("auth").filter(|auth| auth.as_object().is_some());
    Config {
        api_key: text(value, "api_key").to_string(),
        base_url: text(value, "base_url").to_string(),
        method: text(value, "method").to_string(),
        auth: auth.map(tokens_from),
    }
}

#[cfg(test)]
mod tests {
    use super::{config_from, config_json};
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
        let saved = config_json(&config).to_json();
        assert_eq!(config_from(&json::parse(&saved).unwrap()), config);
        assert_eq!(config_from(&json::parse("{}").unwrap()), Config::default());
    }
}

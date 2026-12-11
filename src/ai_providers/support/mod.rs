pub mod defaults;
pub mod device_code;
pub mod flow;
pub mod limits;
pub mod oauth;
pub mod time;

#[cfg(any(test, feature = "testing"))]
pub mod host;

use crate::ai_providers::jv::Jv;
use json::Value;
use sdk::{Call, Config, Model};

pub fn bearer(token: &str) -> (String, String) {
    ("authorization".to_string(), format!("Bearer {token}"))
}

pub fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_string(), value.to_string())
}

pub fn with_accept_json(headers: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut kept: Vec<(String, String)> = headers
        .into_iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("accept"))
        .collect();
    kept.push(pair("accept", "application/json"));
    kept
}

pub fn root(config: &Config, fallback: &str) -> String {
    if config.base_url.is_empty() {
        fallback.to_string()
    } else {
        config.base_url.trim_end_matches('/').to_string()
    }
}

pub fn get(config: &Config, fallback: &str, headers: Vec<(String, String)>, path: &str) -> Call {
    Call {
        url: format!("{}{path}", root(config, fallback)),
        headers,
        body: None,
    }
}

pub fn reasoning(model: &mut Model, on: bool) {
    let caps = model.capabilities.get_or_insert_with(Default::default);
    caps.reasoning |= on;
}

pub fn items<'a>(value: &'a json::Value, key: &str) -> Result<&'a [json::Value], String> {
    value
        .at(key)
        .as_array()
        .ok_or_else(|| format!("the model list has no `{key}` array; check the provider's answer"))
}

pub fn refreshable(config: &Config) -> Result<&sdk::Tokens, String> {
    let auth = config
        .auth
        .as_ref()
        .ok_or("subscription credential is missing; sign in again")?;
    if auth.access_token.is_empty() || auth.refresh_token.is_empty() {
        return Err("subscription needs access_token and refresh_token; sign in again".to_string());
    }
    Ok(auth)
}

pub fn cache_ttl(turn: &sdk::Turn, long: &str, short: &str) -> Option<String> {
    match turn.cache() {
        sdk::Cache::Long => Some(long.to_string()),
        sdk::Cache::Short => Some(short.to_string()),
        sdk::Cache::None => None,
    }
}

pub fn effort_index(effort: &str) -> Option<usize> {
    EFFORTS.iter().position(|known| *known == effort)
}

pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

pub fn efforts_of(levels: &[String]) -> Vec<String> {
    EFFORTS
        .iter()
        .filter(|level| levels.iter().any(|known| known == *level))
        .map(|level| (*level).to_string())
        .collect()
}

pub fn int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    let end = trimmed
        .char_indices()
        .find(|(at, c)| !(c.is_ascii_digit() || (*at == 0 && matches!(c, '-' | '+'))))
        .map_or(trimmed.len(), |(at, _)| at);
    trimmed[..end].parse().ok()
}

pub fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

pub fn text_value(value: &Value) -> Option<String> {
    Some(value.as_text().trim().to_string()).filter(|text| !text.is_empty())
}

pub fn text_field(value: &Value, key: &str) -> Option<String> {
    text_value(value.at(key))
}

pub fn email(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (trimmed.contains('@') && trimmed.len() <= 254).then(|| trimmed.to_string())
}

pub fn integer(value: &Value, key: &str) -> Option<u64> {
    value
        .number(key)
        .filter(|n| n.fract() == 0.0 && *n >= 0.0)
        .map(|n| n as u64)
}

pub fn nearest(levels: &[String], effort: &str) -> String {
    let asked = effort_index(effort).unwrap_or(1);
    EFFORTS[..=asked]
        .iter()
        .rev()
        .find(|each| levels.iter().any(|known| known == *each))
        .map_or_else(
            || levels.first().cloned().unwrap_or_default(),
            |each| (*each).to_string(),
        )
}

pub fn regional(template: &str, region: &str) -> String {
    template.replace("{region}", region)
}

#[cfg(test)]
mod tests {
    use super::{email, text_field, text_value};
    use crate::ai_providers::jv::parse;
    use json::Value;

    #[test]
    fn a_text_value_is_the_trimmed_string_and_nothing_when_blank_or_not_a_string() {
        let value = parse(r#"{"name":"  Ada ","blank":"  ","count":3}"#).unwrap_or(Value::Null);
        assert_eq!(
            text_value(&Value::String(" x ".into())),
            Some("x".to_string())
        );
        assert_eq!(text_field(&value, "name"), Some("Ada".to_string()));
        assert_eq!(text_field(&value, "blank"), None);
        assert_eq!(text_field(&value, "count"), None);
        assert_eq!(text_field(&value, "missing"), None);
        assert_eq!(text_value(&value), None);
    }

    #[test]
    fn an_email_is_trimmed_needs_an_at_sign_and_fits_the_mail_limit() {
        assert_eq!(email(" a@b.c "), Some("a@b.c".to_string()));
        assert_eq!(email("nobody"), None);
        assert_eq!(email(""), None);
        let long = format!("{}@b.c", "a".repeat(251));
        assert_eq!(email(&long), None);
        assert!(email(&long[1..]).is_some());
    }
}

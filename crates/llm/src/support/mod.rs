pub mod flow;
pub mod limits;
pub mod oauth;
pub mod time;

#[cfg(test)]
pub mod host;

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

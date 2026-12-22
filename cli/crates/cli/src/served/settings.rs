use super::site::configured;
use builtin::store::Store;
use json::Value;
use remote::daemon::Team;
use std::path::Path;

const ADDRESS: &str = "127.0.0.1:4749";

pub struct Settings {
    pub address: String,
    pub url: Option<String>,
    pub team: Team,
}

pub fn settings(config: &Value) -> Settings {
    let server = config.get("server");
    let text = |name: &str| {
        let found = server.and_then(|server| server.get(name));
        let found = found.and_then(Value::as_str).map(str::trim);
        found.filter(|text| !text.is_empty()).map(str::to_string)
    };
    let url = text("url").map(|url| url.trim_end_matches('/').to_string());
    let folders = server.and_then(|server| server.get("folders"));
    let folders = folders.and_then(Value::as_array).unwrap_or_default();
    let signed = server.is_some_and(|server| server.get("sso").is_some());
    let private = match text("sessions").as_deref() {
        Some("all") => false,
        Some(_) => true,
        None => signed,
    };
    Settings {
        team: Team {
            private,
            folders: folders
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
        },
        address: text("address").unwrap_or_else(|| ADDRESS.to_string()),
        url,
    }
}

pub fn team(home: &str) -> Team {
    settings(&configured(Path::new(home))).team
}

pub fn page(home: &str) -> (String, bool) {
    let config = crate::app::machine::kept(home).config().ok().flatten();
    let Settings { address, url, .. } = settings(&config.unwrap_or(Value::Null));
    let published = url.is_some();
    (url.unwrap_or(format!("http://{address}")), published)
}

pub fn published(user: Value, url: &str) -> Value {
    let without = |value: &Value, name: &str| -> Vec<(String, Value)> {
        let fields = value.as_object().unwrap_or_default().iter();
        fields.filter(|(each, _)| each != name).cloned().collect()
    };
    let mut server = without(user.get("server").unwrap_or(&Value::Null), "url");
    server.push(("url".to_string(), Value::String(url.to_string())));
    let mut fields = without(&user, "server");
    fields.push(("server".to_string(), Value::Object(server)));
    Value::Object(fields)
}

#[cfg(test)]
mod tests;

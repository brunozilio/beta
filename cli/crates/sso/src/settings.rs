use crate::grants::Grants;
use json::Value;

const SCOPES: &str = "openid profile email";
const GROUPS: &str = "groups";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub issuer: String,
    pub client: String,
    pub secret: String,
    pub scopes: String,
    pub groups: String,
    pub grants: Grants,
}

pub fn safe(address: &str) -> bool {
    let local = ["http://127.0.0.1:", "http://localhost:"];
    address.starts_with("https://") || local.iter().any(|start| address.starts_with(start))
}

impl Settings {
    pub fn read(given: &Value, secret: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let text = |name: &str| {
            let found = given.get(name).and_then(Value::as_str).map(str::trim);
            found.filter(|text| !text.is_empty()).map(str::to_string)
        };
        let needed = |name: &str| text(name).ok_or(format!("server.sso.{name} is missing"));
        let issuer = needed("issuer")?.trim_end_matches('/').to_string();
        if !safe(&issuer) {
            return Err("server.sso.issuer must be an https:// address".to_string());
        }
        let secret = match text("secret") {
            Some(name) => secret(&name).ok_or(format!(
                "server.sso.secret names the variable {name}, which is not set"
            ))?,
            None => String::new(),
        };
        Ok(Settings {
            issuer,
            client: needed("client")?,
            secret,
            scopes: text("scopes").unwrap_or_else(|| SCOPES.to_string()),
            groups: text("groups").unwrap_or_else(|| GROUPS.to_string()),
            grants: Grants::read(given)?,
        })
    }
}

#[cfg(test)]
mod tests;

use json::Value;
use sso::{Grants, safe};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub metadata: String,
    pub entity: Option<String>,
    pub groups: Option<String>,
    pub grants: Grants,
}

impl Settings {
    pub fn read(given: &Value) -> Result<Settings, String> {
        let saml = given.get("saml").unwrap_or(&Value::Null);
        let text = |name: &str| {
            let found = saml.get(name).and_then(Value::as_str).map(str::trim);
            found.filter(|text| !text.is_empty()).map(str::to_string)
        };
        let metadata = text("metadata").ok_or(
            "server.sso.saml.metadata is missing: give the address or the file of the identity provider's metadata",
        )?;
        if !safe(&metadata) && !metadata.starts_with('/') {
            return Err(
                "server.sso.saml.metadata must be an https:// address or the whole path of a file"
                    .to_string(),
            );
        }
        if given.get("issuer").is_some() {
            return Err(
                "server.sso has both saml and issuer; keep the one your company uses".to_string(),
            );
        }
        Ok(Settings {
            metadata,
            entity: text("entity"),
            groups: text("groups"),
            grants: Grants::read(given)?,
        })
    }
}

#[cfg(test)]
mod tests;

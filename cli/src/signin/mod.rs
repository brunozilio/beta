mod codec;
mod kept;
mod lent;
mod signed;

pub use lent::{ADDRESS_VARIABLE, KEY_VARIABLE, TOKEN_VARIABLE, variable};
pub use signed::Signins;

use codec::{config_from, whole_json};
use json::Value;
use sdk::ports::Vault;
use sdk::{Config, Info};

pub const KEYS: [&str; 2] = ["providers", "settings"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub info: Info,
    pub connected: bool,
}

fn listed(config: Option<&Value>) -> &[(String, Value)] {
    let listed = config.and_then(|config| config.get("providers"));
    listed.and_then(Value::as_object).unwrap_or_default()
}

fn stored(config: Option<&Value>, vault: &dyn Vault) -> Result<Vec<(String, Config)>, String> {
    let read = |(id, value): &(String, Value)| {
        let config = config_from(value);
        match codec::holds_secret(value) {
            true => Ok((id.clone(), config)),
            false => Ok((id.clone(), kept::read(vault, id, config)?)),
        }
    };
    listed(config).iter().map(read).collect()
}

pub fn export(config: Option<&Value>, vault: &dyn Vault, provider: &str) -> Result<String, String> {
    let all = stored(config, vault)?;
    let found = all.iter().find(|(id, _)| id == provider);
    let (_, config) = found.ok_or_else(|| {
        format!(
            "{provider} is not connected on this machine; connect it with /provider {provider} first"
        )
    })?;
    Ok(whole_json(config).to_json())
}

#[cfg(test)]
mod tests;

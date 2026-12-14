use crate::codec::{config_from, whole_json};
use crate::saved::Saved;
use sdk::Config;
use sdk::ports::{Environment, Vault};

pub fn variable(provider: &str) -> String {
    let id = provider.to_ascii_uppercase().replace('-', "_");
    sys::brand::variable(&format!("SIGN_IN_{id}"))
}

pub fn export(
    config: Option<&json::Value>,
    vault: &dyn Vault,
    provider: &str,
) -> Result<String, String> {
    let saved = Saved::load(config, vault)?;
    let config = saved.config(provider).ok_or_else(|| {
        format!(
            "{provider} is not connected on this machine; connect it with /connect {provider} first"
        )
    })?;
    Ok(whole_json(config).to_json())
}

pub fn lent(env: &dyn Environment, provider: &str) -> Result<Option<Config>, String> {
    let name = variable(provider);
    let Some(text) = env.var(&name).filter(|text| !text.trim().is_empty()) else {
        return Ok(None);
    };
    let copy_again = || {
        format!(
            "{name} holds no sign-in; set it to what `{} sign-in {provider}` prints",
            sys::brand::name()
        )
    };
    let value = json::parse(text.trim()).map_err(|_| copy_again())?;
    let config = config_from(&value);
    let signed = config
        .auth
        .as_ref()
        .is_some_and(|auth| !auth.access_token.is_empty() || !auth.refresh_token.is_empty());
    if config.keyed() || signed {
        Ok(Some(config))
    } else {
        Err(copy_again())
    }
}

#[cfg(test)]
mod tests;

use super::codec::config_from;
use sdk::ports::Environment;
use sdk::{Config, Settings, Tokens};

pub const TOKEN_VARIABLE: &str = "token_variable";
pub const KEY_VARIABLE: &str = "key_variable";
pub const ADDRESS_VARIABLE: &str = "address_variable";

pub fn variable(provider: &str) -> String {
    let id = provider.to_ascii_uppercase().replace('-', "_");
    sys::brand::variable(&format!("SIGN_IN_{id}"))
}

pub fn lent(
    env: &dyn Environment,
    provider: &str,
    settings: &Settings,
) -> Result<Option<Config>, String> {
    if let Some(config) = exported(env, provider)? {
        return Ok(Some(config));
    }
    let given = |key: &str| {
        let variable = settings.get(key);
        let value = (!variable.is_empty()).then(|| env.var(variable)).flatten();
        let value = value.map(|value| value.trim().to_string());
        value.filter(|value| !value.is_empty())
    };
    let key = given(KEY_VARIABLE);
    let token = given(TOKEN_VARIABLE);
    if key.is_none() && token.is_none() {
        return Ok(None);
    }
    let address = given(ADDRESS_VARIABLE).unwrap_or_default();
    Ok(Some(lent_config(key, token, &address)))
}

fn exported(env: &dyn Environment, provider: &str) -> Result<Option<Config>, String> {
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

fn lent_config(key: Option<String>, token: Option<String>, address: &str) -> Config {
    let auth = token.map(|access_token| Tokens {
        access_token,
        ..Tokens::default()
    });
    Config {
        api_key: key.unwrap_or_default(),
        base_url: address.trim_end_matches('/').to_string(),
        auth,
        ..Config::default()
    }
}

#[cfg(test)]
mod tests;

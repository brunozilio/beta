use super::codec::{secret_json, with_secret};
use sdk::Config;
use sdk::ports::Vault;

const TRIES: usize = 7;

fn key(id: &str) -> String {
    format!("provider:{id}")
}

pub fn read(vault: &dyn Vault, id: &str, config: Config) -> Result<Config, String> {
    let held = vault.get(&key(id))?;
    Ok(match held {
        Some(secret) => with_secret(config, &secret),
        None => config,
    })
}

pub fn write(vault: &dyn Vault, id: &str, config: Option<&Config>) -> Result<(), String> {
    let secret = config.and_then(secret_json);
    if vault.get(&key(id))? == secret {
        return Ok(());
    }
    vault.put(&key(id), secret.as_ref())
}

pub fn alone(vault: &dyn Vault, id: &str, work: &mut dyn FnMut()) -> Result<(), String> {
    vault.alone(&key(id), work)
}

pub fn renew(vault: &dyn Vault, id: &str, config: &Config) -> Result<(), String> {
    match secret_json(config) {
        Some(secret) if vault.get(&key(id))?.as_ref() != Some(&secret) => {
            let mut kept = vault.renew(&key(id), &secret);
            for _ in 1..TRIES {
                if kept.is_ok() {
                    break;
                }
                kept = vault.renew(&key(id), &secret);
            }
            kept
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;

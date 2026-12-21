use builtin::store::JsonVault;
use json::Value;
use sdk::ports::Vault;
use std::path::Path;

const KEPT: &str = "server.secrets";

pub type Changes = Vec<(String, Option<String>)>;

fn vault(home: &Path) -> JsonVault<'static> {
    JsonVault {
        files: &local::files::Files,
        home: home.to_string_lossy().into_owned(),
    }
}

fn held(home: &Path) -> Result<Vec<(String, Value)>, String> {
    let kept = vault(home).get(KEPT)?;
    Ok(kept
        .as_ref()
        .and_then(Value::as_object)
        .unwrap_or_default()
        .to_vec())
}

pub fn kept(home: &Path, name: &str) -> Option<String> {
    let all = held(home).ok()?;
    let found = all.into_iter().find(|(each, _)| each == name)?;
    found
        .1
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

pub fn secret(home: &Path, name: &str) -> Option<String> {
    kept(home, name).or_else(|| super::site::variable(name))
}

pub fn pending(home: &Path, changes: &Changes, name: &str) -> Option<String> {
    match changes.iter().find(|(each, _)| each == name) {
        Some((_, Some(value))) => Some(value.clone()),
        Some((_, None)) => super::site::variable(name),
        None => secret(home, name),
    }
}

pub fn keep(home: &Path, changes: &Changes) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    let mut all = held(home)?;
    for (name, value) in changes {
        all.retain(|(each, _)| each != name);
        if let Some(value) = value {
            all.push((name.clone(), Value::String(value.clone())));
        }
    }
    let kept = (!all.is_empty()).then_some(Value::Object(all));
    vault(home).put(KEPT, kept.as_ref())
}

#[cfg(test)]
mod tests;

use json::Value;
use local::sandbox::network::Network;
use local::sandbox::{Away, Sandbox, Settings};
use std::path::Path;

const KEY: &str = "sandbox";
const COMMANDS: &str = "sandbox_commands";
const OFF: &str = "off";
pub const RUNTIMES: [&str; 2] = ["docker", "podman"];
const IMAGE: &str = "buildpack-deps:stable";
const GIT: &str = "GIT_CONFIG_";

pub fn on(user: &Value) -> bool {
    match user.get(KEY) {
        None | Some(Value::Null) => false,
        Some(given) => given.as_str() != Some(OFF),
    }
}

pub fn served(user: &Value) -> Option<Value> {
    if !matches!(user.get(KEY), None | Some(Value::Null)) {
        return None;
    }
    let Value::Object(mut fields) = user.clone() else {
        return served(&Value::Object(Vec::new()));
    };
    fields.retain(|(name, _)| name != KEY);
    fields.push((KEY.to_string(), Value::String(RUNTIMES[0].to_string())));
    Some(Value::Object(fields))
}

fn listed(given: &Value, name: &str) -> Result<Vec<String>, String> {
    let Some(list) = given.get(name) else {
        return Ok(Vec::new());
    };
    let texts = list.as_array().and_then(|list| {
        let each = list.iter().map(|each| each.as_str().map(str::to_string));
        each.collect::<Option<Vec<String>>>()
    });
    texts.ok_or_else(|| format!("sandbox.{name} in config.json must be a list of texts"))
}

fn settings(given: &Value, variables: &[(String, String)]) -> Result<Settings, String> {
    let text = |name: &str| given.get(name).and_then(Value::as_str);
    let runtime = given
        .as_str()
        .or_else(|| text("runtime"))
        .unwrap_or(RUNTIMES[0]);
    if !RUNTIMES.contains(&runtime) {
        return Err(format!(
            "sandbox in config.json must be \"off\", \"docker\" or \"podman\", not {runtime:?}"
        ));
    }
    let network = match text("network") {
        None | Some("on") => Network::Own,
        Some("shared") => Network::Shared,
        Some("off") => Network::Off,
        Some(other) => {
            return Err(format!(
                "sandbox.network in config.json must be \"on\", \"shared\" or \"off\", not {other:?}"
            ));
        }
    };
    let passed = listed(given, "environment")?;
    let goes = |name: &str| {
        let light = super::lighter::NAMES.contains(&name);
        light || name.starts_with(GIT) || passed.iter().any(|each| each == name)
    };
    let hooks = variables
        .iter()
        .filter(|(name, value)| name.starts_with(GIT) && value.starts_with('/'))
        .map(|(_, folder)| folder.clone());
    let mut mounts = listed(given, "mounts")?;
    mounts.extend(hooks);
    Ok(Settings {
        runtime: runtime.to_string(),
        image: text("image").unwrap_or(IMAGE).to_string(),
        network,
        memory: text("memory").unwrap_or_default().to_string(),
        cpus: text("cpus").unwrap_or_default().to_string(),
        mounts,
        variables: variables
            .iter()
            .filter(|(name, _)| goes(name))
            .cloned()
            .collect(),
    })
}

pub fn of(
    user: &Value,
    (root, home): (&str, &str),
    variables: &[(String, String)],
) -> Result<Option<Sandbox>, String> {
    match user.get(KEY).filter(|_| on(user)) {
        Some(given) => {
            let sandbox = Sandbox::new(settings(given, variables)?, root);
            Ok(Some(sandbox.hiding(home)))
        }
        None => Ok(None),
    }
}

pub fn away(sandbox: Option<Sandbox>, home: &str) -> Option<Sandbox> {
    let sandbox = sandbox?;
    let task = std::env::var(toolbox::tasks::variable()).unwrap_or_default();
    let program = std::env::current_exe().ok();
    let Some(program) = program.filter(|_| !task.is_empty() && sandbox.holds_task()) else {
        return Some(sandbox);
    };
    let placed = Path::new(home).join(toolbox::tasks::BOARD);
    Some(sandbox.placed(Away {
        program,
        placed: placed.join("placed").join(task),
    }))
}

pub fn contains(user: Option<&Value>, sandbox: Option<&Sandbox>) -> bool {
    let started = std::env::var_os(toolbox::tasks::variable()).is_some();
    started && sandbox.is_some_and(Sandbox::holds_task) && runs(user)
}

fn runs(user: Option<&Value>) -> bool {
    let given = user.and_then(|user| user.get(COMMANDS));
    match given {
        None | Some(Value::Null) => true,
        Some(given) => given.as_str() == Some("run"),
    }
}

#[cfg(test)]
mod tests;

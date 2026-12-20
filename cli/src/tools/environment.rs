use super::connector;
use json::Value;

const KEY: &str = "environment";
const PASSED: [&str; 23] = [
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_*",
    "TERM",
    "TMPDIR",
    "TZ",
    "SSH_AUTH_SOCK",
    "JAVA_HOME",
    "MAVEN_HOME",
    "MAVEN_OPTS",
    "GRADLE_USER_HOME",
    "VIRTUAL_ENV",
    "PYENV_ROOT",
    "NVM_DIR",
    "NODE_EXTRA_CA_CERTS",
    "AWS_PROFILE",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "GH_HOST",
];
const PROXIES: [&str; 8] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "all_proxy",
];

#[derive(Debug)]
pub struct Passed {
    pub variables: Vec<(String, String)>,
    pub held: Vec<String>,
}

pub fn passed(
    config: &Value,
    withheld: &[&str],
    variables: Vec<(String, String)>,
) -> Result<Passed, String> {
    let added = added(config)?;
    let listed = config.get("connectors").and_then(Value::as_array);
    let telemetry = config.get("telemetry").into_iter();
    let entries = listed.unwrap_or_default().iter().chain(telemetry);
    let mut secrets: Vec<String> = entries.flat_map(connector::variables).collect();
    secrets.extend(withheld.iter().map(|name| name.to_string()));
    let allowed = |name: &str| {
        let mut patterns = PASSED
            .iter()
            .chain(PROXIES.iter())
            .copied()
            .chain(added.iter().map(String::as_str));
        patterns.any(|pattern| matches(pattern, name))
            && !secrets.iter().any(|secret| secret == name)
    };
    let held = |name: &str, value: &str| {
        PROXIES.contains(&name) && signed_in(value) && !added.iter().any(|each| each == name)
    };
    let mut passed = Passed {
        variables: Vec::new(),
        held: Vec::new(),
    };
    for (name, value) in variables.into_iter().filter(|(name, _)| allowed(name)) {
        if held(&name, &value) {
            passed.held.push(name);
        } else {
            passed.variables.push((name, value));
        }
    }
    Ok(passed)
}

pub fn harmless(name: &str) -> bool {
    let mut all = PASSED.iter().chain(PROXIES.iter());
    all.any(|pattern| matches(pattern, name))
}

fn signed_in(address: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.contains('@')
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix),
        None => name == pattern,
    }
}

fn added(config: &Value) -> Result<Vec<String>, String> {
    let listed = match config.get(KEY) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(listed)) => listed,
        Some(_) => {
            return Err(format!(
                "the `{KEY}` setting must be a list of variable names; fix it or remove it"
            ));
        }
    };
    let named = |each: &Value| {
        let name = each.as_str().unwrap_or_default();
        let bare = name.strip_suffix('*').unwrap_or(name);
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        if !bare.is_empty() && bare.chars().all(plain) {
            Ok(name.to_string())
        } else {
            Err(format!(
                "the `{KEY}` setting lists `{name}`; give a variable name such as MAVEN_OPTS or a prefix such as LC_*"
            ))
        }
    };
    listed.iter().map(named).collect()
}

#[cfg(test)]
mod tests;

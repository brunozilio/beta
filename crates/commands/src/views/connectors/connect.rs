use super::catalog;
use super::listing::{offered, summary};
use super::server::addressed;
use super::{USAGE, save, text};
use crate::app::App;
use builtin::tools::connector::grant::{self, Grant};
use builtin::tools::connector::kept::{self, Kept, Values};
use builtin::tools::connector::{self, Service};
use json::Value;
use sdk::ports::Environment;

pub enum Secret {
    Open,
    Grant(Grant),
    Kept(Values),
}

impl Secret {
    fn auth(&self) -> Option<&'static str> {
        match self {
            Secret::Open => None,
            Secret::Grant(_) => Some("grant"),
            Secret::Kept(_) => Some("kept"),
        }
    }

    fn grant(&self) -> Option<Grant> {
        match self {
            Secret::Grant(grant) => Some(grant.clone()),
            _ => None,
        }
    }

    fn values(&self) -> Values {
        match self {
            Secret::Kept(values) => values.clone(),
            _ => Vec::new(),
        }
    }
}

fn entry(
    name: &str,
    url: &str,
    token: &str,
    env: &dyn Environment,
) -> Result<Vec<(String, Value)>, String> {
    let preset = catalog::find(name);
    let url = match (url, preset) {
        ("", Some(preset)) if !preset.url.is_empty() => preset.url,
        ("", Some(preset)) => {
            return Err(format!(
                "give the address of your {}: /tools add {name} {}",
                preset.label, preset.example
            ));
        }
        ("", None) => return Err(format!("give the address of the MCP server: {USAGE}")),
        (url, _) => url,
    };
    let token = match (token, preset) {
        ("", Some(preset)) => preset.token,
        (token, _) => token,
    };
    let kind = if preset.is_some() { "rest" } else { "mcp" };
    let owned = |(key, value): (&str, &str)| (key.to_string(), text(value));
    let mut entry = vec![("name", name), ("kind", kind), ("url", url)];
    if !token.is_empty() {
        entry.push(("token", token));
    }
    let Some(preset) = preset else {
        return Ok(entry.into_iter().map(owned).collect());
    };
    let signed = !preset.scheme.is_empty();
    let user = env.var(preset.user).is_some_and(|user| !user.is_empty());
    if signed || user {
        entry.push(("user", preset.user));
    }
    let given = [("header", preset.header), ("scheme", preset.scheme)];
    entry.extend(given.into_iter().filter(|(_, value)| !value.is_empty()));
    entry.push(("about", preset.about));
    let mut entry: Vec<(String, Value)> = entry.into_iter().map(owned).collect();
    if !preset.headers.is_empty() {
        let headers = preset.headers.iter().copied().map(owned).collect();
        entry.push(("headers".to_string(), Value::Object(headers)));
    }
    Ok(entry)
}

pub fn add(app: &mut App, name: &str, url: &str, token: &str) -> Result<(), String> {
    connect(app, name, (url, token), Secret::Open)
}

fn reached(app: &App, name: &str, probe: &Service) -> Result<(String, Option<String>), String> {
    let Some(preset) = catalog::find(name) else {
        let summary = summary(&offered(app, probe)?);
        let said =
            format!("Connected {name}: {summary}. The agent reaches it with connector_call.");
        return Ok((said, Some(format!("MCP server with {summary}."))));
    };
    let wire = connector::Wire {
        http: app.host.http,
        clock: app.host.clock,
        random: app.host.random,
    };
    connector::reach(&wire, probe, preset.probe).map_err(|why| {
        let refused = ["answered 401", "answered 403"]
            .iter()
            .any(|code| why.contains(code));
        match refused {
            true => format!(
                "{name} did not accept the credentials; check them and connect again. {why}"
            ),
            false => format!("{name} did not answer: {why}"),
        }
    })?;
    let said =
        format!("Connected {name}. The agent reaches it with connector_get and connector_post.");
    Ok((said, None))
}

pub fn connect(
    app: &mut App,
    name: &str,
    (url, token): (&str, &str),
    secret: Secret,
) -> Result<(), String> {
    let host = app.host;
    let plain =
        |letter: char| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_';
    if !token.chars().all(plain) {
        return Err(
            "a token typed here stays on the screen; give the name of the environment variable that holds it, such as JIRA_TOKEN"
                .to_string(),
        );
    }
    let env = Kept {
        env: host.env,
        values: secret.values(),
    };
    let mut entry = entry(name, &addressed(url), token, &env)?;
    let auth = secret.auth().map(|auth| ("auth".to_string(), text(auth)));
    entry.extend(auth);
    let mut probe = connector::service(&Value::Object(entry.clone()), &env)?;
    probe.grant = secret.grant();
    let (said, about) = reached(app, name, &probe)?;
    entry.extend(about.map(|about| ("about".to_string(), text(&about))));
    let entry = Value::Object(entry);
    let mut service = connector::service(&entry, &env)?;
    service.grant = secret.grant();
    match &secret {
        Secret::Kept(values) => kept::keep(host.vault, name, values)?,
        _ => grant::keep(host.vault, name, service.grant.as_ref())?,
    }
    save(app, entry, service)?;
    app.console.brief(&said)
}

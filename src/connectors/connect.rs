use super::listing::{offered, summary};
use super::preset::address_title;
use super::server::addressed;
use super::{USAGE, others, text, variable};
use crate::app::App;
use crate::catalog;
use crate::screen::lock;
use builtin::tools::connector::{self, Service};
use builtin::tools::grant::{self, Grant};
use json::Value;
use std::io::Write;

fn entry(
    name: &str,
    url: &str,
    token: &str,
    variable: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<(String, Value)>, String> {
    let preset = catalog::find(name);
    let url = match (url, preset) {
        ("", Some(preset)) if !preset.url.is_empty() => preset.url,
        ("", Some(preset)) => {
            return Err(format!(
                "give the address of your {}: /connector add {name} {}",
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
    if signed || variable(preset.user).is_some_and(|user| !user.is_empty()) {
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

pub fn add<W: Write + Send>(
    app: &mut App<W>,
    name: &str,
    url: &str,
    token: &str,
) -> Result<(), String> {
    connect(app, name, (url, token), None)
}

fn reached<W: Write + Send>(
    app: &App<W>,
    name: &str,
    probe: &Service,
) -> Result<(String, Option<String>), String> {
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
        format!("{name} did not accept the call ({why}); check the address and the token variable")
    })?;
    let said =
        format!("Connected {name}. The agent reaches it with connector_get and connector_post.");
    Ok((said, None))
}

pub fn connect<W: Write + Send>(
    app: &mut App<W>,
    name: &str,
    (url, token): (&str, &str),
    grant: Option<Grant>,
) -> Result<(), String> {
    let host = app.host;
    let store = grant::store(&app.session.config_path());
    let plain =
        |letter: char| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_';
    if !token.chars().all(plain) {
        return Err(
            "a token typed here stays on the screen; give the name of the environment variable that holds it, such as JIRA_TOKEN"
                .to_string(),
        );
    }
    let asked = match catalog::find(name) {
        Some(preset) if url.is_empty() && preset.url.is_empty() => {
            lock(&app.ui).text(&address_title(preset))?
        }
        _ => None,
    };
    let url = addressed(asked.as_deref().unwrap_or(url));
    let mut entry = entry(name, &url, token, &variable)?;
    if grant.is_some() {
        entry.push(("auth".to_string(), text("grant")));
    }
    let mut probe = connector::service(&Value::Object(entry.clone()), &variable)?;
    probe.grant = grant.clone();
    let (said, about) = reached(app, name, &probe)?;
    entry.extend(about.map(|about| ("about".to_string(), text(&about))));
    let entry = Value::Object(entry);
    let mut service = connector::service(&entry, &variable)?;
    service.grant = grant;
    service.store = store.clone();
    grant::keep(host.files, &store, name, service.grant.as_ref())?;
    let mut saved = others(app, name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.borrow_mut();
    services.retain(|each| each.name != name);
    services.push(service);
    drop(services);
    app.screen.notice(&said)
}

use crate::app::App;
use crate::catalog::{self, CATALOG, Preset};
use crate::screen::lock;
use builtin::tools::connector::{self, Kind, Service};
use json::Value;
use std::io::Write;

const NAMED: usize = 8;
const USAGE: &str = "/connector add <name> <url> [TOKEN_VARIABLE]";
const CONNECT: &str = "Connect an MCP server";
const AUTHENTICATIONS: [&str; 3] = [
    "No authentication",
    "Authorization: a token sent with each call",
    "OAuth: sign in on the browser",
];
const TOKEN_VARIABLE: &str =
    "Name of the environment variable that holds the token, such as DOCS_TOKEN";
const NO_OAUTH: &str = "the OAuth sign-in for MCP servers is not built yet; connect a server that takes no authentication or a token";

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => choose(app),
        ["add", name] => add(app, name, "", ""),
        ["add", name, second] if second.contains(['.', ':']) => add(app, name, second, ""),
        ["add", name, token] => add(app, name, "", token),
        ["add", name, url, token] => add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(format!(
            "use /connector to list, {USAGE} to connect, or /connector remove <name>"
        )),
    }
}

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

fn state(service: &Service) -> String {
    match &service.headers {
        Ok(_) => "ready".to_string(),
        Err(problem) => problem.clone(),
    }
}

fn line(service: &Service) -> String {
    format!(
        "{:<12} {:<5} {}  {}",
        service.name,
        service.kind.label(),
        service.url,
        state(service)
    )
}

fn missing(services: &[Service]) -> Vec<&'static Preset> {
    let connected = |preset: &&Preset| services.iter().any(|each| each.name == preset.name);
    CATALOG.iter().filter(|each| !connected(each)).collect()
}

fn listed(services: &[Service]) -> String {
    let mut lines: Vec<String> = services.iter().map(line).collect();
    if lines.is_empty() {
        lines.push("No service is connected.".to_string());
    }
    let names: Vec<&str> = missing(services).iter().map(|each| each.name).collect();
    if !names.is_empty() {
        lines.push(format!(
            "Not connected yet: {}. Connect one with /connector add <name>.",
            names.join(", ")
        ));
    }
    lines.push(format!("Connect an MCP server with {USAGE}."));
    lines.join("\n")
}

fn choose<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let services = app.services.borrow().clone();
    let presets = missing(&services);
    let mut names: Vec<String> = services.iter().map(line).collect();
    names.extend(presets.iter().map(|each| format!("Connect {}", each.label)));
    names.push(CONNECT.to_string());
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Connectors", &labels, Vec::new())?;
    let Some(at) = picked else {
        return app.screen.notice(&listed(&services));
    };
    if let Some(service) = services.get(at) {
        return check(app, service);
    }
    match presets.get(at - services.len()) {
        Some(preset) => add(app, preset.name, "", ""),
        None => guided(app),
    }
}

pub fn named(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', ':', '?']).next().unwrap_or("");
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    let label = match labels.len() {
        0 => "mcp",
        1 => labels[0],
        count => labels[count - 2],
    };
    let plain = |letter: char| match letter.to_ascii_lowercase() {
        kept if kept.is_ascii_lowercase() || kept.is_ascii_digit() => kept,
        _ => '_',
    };
    label.chars().map(plain).collect()
}

fn guided<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let asked = lock(&app.ui).text("Address of the MCP server, such as mcp.example.com/mcp")?;
    let Some(url) = asked else {
        return Ok(());
    };
    let picked = lock(&app.ui).choose("How the server authenticates", &[], &AUTHENTICATIONS)?;
    let token = match picked {
        None => return Ok(()),
        Some(0) => String::new(),
        Some(1) => match lock(&app.ui).text(TOKEN_VARIABLE)? {
            Some(variable) => variable,
            None => return Ok(()),
        },
        Some(_) => return Err(NO_OAUTH.to_string()),
    };
    add(app, &named(&url), &url, &token)
}

fn offered<W: Write + Send>(app: &App<W>, service: &Service) -> Result<Vec<String>, String> {
    let tools = connector::offered(app.host.http, service)?;
    let name = |tool: &Value| tool.get("name").and_then(Value::as_str).map(str::to_string);
    Ok(tools.iter().filter_map(name).collect())
}

fn summary(tools: &[String]) -> String {
    let shown: Vec<&str> = tools.iter().take(NAMED).map(String::as_str).collect();
    let more = match tools.len() > NAMED {
        true => format!(" and {} more", tools.len() - NAMED),
        false => String::new(),
    };
    format!("{} tools: {}{more}", tools.len(), shown.join(", "))
}

fn check<W: Write + Send>(app: &App<W>, service: &Service) -> Result<(), String> {
    if service.kind == Kind::Rest {
        return app
            .screen
            .notice(&format!("{}\n{}", line(service), service.about));
    }
    let tools = offered(app, service)?;
    app.screen.notice(&format!(
        "{} answers with {}",
        service.name,
        summary(&tools)
    ))
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn entry(name: &str, url: &str, token: &str) -> Result<Vec<(String, Value)>, String> {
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

fn add<W: Write + Send>(
    app: &mut App<W>,
    name: &str,
    url: &str,
    token: &str,
) -> Result<(), String> {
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
            let title = format!(
                "Address of your {}, such as {}",
                preset.label, preset.example
            );
            lock(&app.ui).text(&title)?
        }
        _ => None,
    };
    let url = asked.as_deref().unwrap_or(url);
    let url = match url.is_empty() || url.contains("://") {
        true => url.to_string(),
        false => format!("https://{url}"),
    };
    let mut entry = entry(name, &url, token)?;
    let probe = connector::service(&Value::Object(entry.clone()), &variable)?;
    let said = match catalog::find(name) {
        Some(preset) => {
            let wire = connector::Wire {
                http: app.host.http,
                clock: app.host.clock,
                random: app.host.random,
            };
            connector::reach(&wire, &probe, preset.probe).map_err(|why| {
                format!("{name} did not accept the call ({why}); check the address and the token variable")
            })?;
            format!("Connected {name}. The agent reaches it with connector_get and connector_post.")
        }
        None => {
            let summary = summary(&offered(app, &probe)?);
            entry.push((
                "about".to_string(),
                text(&format!("MCP server with {summary}.")),
            ));
            format!("Connected {name}: {summary}. The agent reaches it with connector_call.")
        }
    };
    let entry = Value::Object(entry);
    let service = connector::service(&entry, &variable)?;
    let mut saved = others(app, name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.borrow_mut();
    services.retain(|each| each.name != name);
    services.push(service);
    drop(services);
    app.screen.notice(&said)
}

fn others<W: Write + Send>(app: &App<W>, name: &str) -> Vec<Value> {
    let named = |each: &&Value| each.get("name").and_then(Value::as_str) != Some(name);
    let kept = app.session.connectors().iter().filter(named);
    kept.cloned().collect()
}

fn remove<W: Write + Send>(app: &mut App<W>, name: &str) -> Result<(), String> {
    let known = app.services.borrow().iter().any(|each| each.name == name);
    if !known {
        return Err(format!(
            "there is no connector named {name}; list them with /connector"
        ));
    }
    let kept = others(app, name);
    app.session.set_connectors(kept)?;
    app.services.borrow_mut().retain(|each| each.name != name);
    app.screen.brief(&format!("Removed the connector {name}."))
}

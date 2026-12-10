use crate::app::App;
use crate::catalog::{self, CATALOG, Preset};
use crate::screen::lock;
use crate::signin;
use builtin::tools::connector::{self, Kind, Service};
use builtin::tools::grant::{self, Grant};
use json::Value;
use sdk::ports::Shell;
use std::io::Write;

const NAMED: usize = 8;
const USAGE: &str = "/connector add <name> <url> [TOKEN_VARIABLE | oauth]";
const CONNECT: &str = "Connect an MCP server";
const GITHUB_VARIABLE: &str = "GITHUB_TOKEN";
const GITHUB_COMMAND: &str = "gh auth token";
const GITHUB_WAIT_MS: u64 = 10_000;
const TOKEN: &str = "Token of the server";
const AUTHENTICATIONS: [&str; 3] = [
    "No authentication",
    "Authorization: a token sent with each call",
    "OAuth: sign in on the browser",
];

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => choose(app),
        ["add", name] => add(app, name, "", ""),
        ["add", name, second] if second.contains(['.', ':']) => add(app, name, second, ""),
        ["add", name, token] => add(app, name, "", token),
        ["add", name, url, "oauth"] => signed(app, name, url),
        ["add", name, url, token] => add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(format!(
            "use /connector to list, {USAGE} to connect, or /connector remove <name>"
        )),
    }
}

pub fn variable(shell: &dyn Shell, name: &str) -> Option<String> {
    let set = std::env::var(name).ok().filter(|found| !found.is_empty());
    if set.is_some() || name != GITHUB_VARIABLE {
        return set;
    }
    let output = shell.run(GITHUB_COMMAND, ".", GITHUB_WAIT_MS).ok()?;
    let token = output.text.trim();
    let whole = output.status == 0 && !token.is_empty() && !token.contains(char::is_whitespace);
    whole.then(|| token.to_string())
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
    let url = addressed(&url);
    let grant = match picked {
        None => return Ok(()),
        Some(0) => None,
        Some(1) => match lock(&app.ui).secret(TOKEN)? {
            Some(access) => Some(Grant {
                access,
                ..Grant::default()
            }),
            None => return Ok(()),
        },
        Some(_) => return signed(app, &named(&url), &url),
    };
    connect(app, &named(&url), (&url, ""), grant)
}

fn signed<W: Write + Send>(app: &mut App<W>, name: &str, url: &str) -> Result<(), String> {
    let url = addressed(url);
    app.screen
        .notice_for_now("Sign in on the browser; this waits for you to finish there.")?;
    let signed = signin::mcp(app.host, &url);
    app.screen.withdraw()?;
    connect(app, name, (&url, ""), Some(signed?))
}

fn addressed(url: &str) -> String {
    match url.is_empty() || url.contains("://") {
        true => url.to_string(),
        false => format!("https://{url}"),
    }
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

fn add<W: Write + Send>(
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

fn connect<W: Write + Send>(
    app: &mut App<W>,
    name: &str,
    (url, token): (&str, &str),
    grant: Option<Grant>,
) -> Result<(), String> {
    let host = app.host;
    let variable = |name: &str| variable(host.shell, name);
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
            let title = format!(
                "Address of your {}, such as {}",
                preset.label, preset.example
            );
            lock(&app.ui).text(&title)?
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
    let store = grant::store(&app.session.config_path());
    grant::keep(app.host.files, &store, name, None)?;
    app.services.borrow_mut().retain(|each| each.name != name);
    app.screen.brief(&format!("Removed the connector {name}."))
}

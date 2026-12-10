use crate::app::App;
use crate::browsing;
use crate::catalog::{self, CATALOG, Preset};
use crate::commands::{BACK, CONNECTED};
use crate::panel;
use crate::screen::lock;
use crate::signin;
use builtin::tools::connector::{self, Kind, Service};
use builtin::tools::grant::{self, Grant};
use json::Value;
use std::io::Write;

const NAMED: usize = 8;
const USAGE: &str = "/connector add <name> <url> [TOKEN_VARIABLE | oauth]";
const CONNECT: &str = "Connect an MCP server";
const TOKEN: &str = "Token of the server";
const AUTHENTICATIONS: [&str; 4] = [
    "No authentication",
    "Authorization: a token sent with each call",
    "OAuth: sign in on the browser",
    BACK,
];

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => choose(app),
        ["add", name] => match catalog::find(name) {
            Some(preset) => steps(app, preset),
            None => add(app, name, "", ""),
        },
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

pub fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|found| !found.is_empty())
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
    names.push(BACK.to_string());
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Connectors", &labels, Vec::new())?;
    let at = match picked {
        Some(at) if at + 1 < labels.len() => at,
        Some(_) => return Ok(()),
        None if app.interactive => return Ok(()),
        None => return app.screen.notice(&listed(&services)),
    };
    if let Some(service) = services.get(at) {
        return manage(app, service);
    }
    match presets.get(at - services.len()) {
        Some(preset) => steps(app, preset),
        None => guided(app),
    }
}

fn steps<W: Write + Send>(app: &mut App<W>, preset: &Preset) -> Result<(), String> {
    if !preset.browser.is_empty() {
        let ways = [
            "Through the browser: your own signed-in session",
            "With a token: the REST API",
            BACK,
        ];
        let title = format!("How to reach {}", preset.label);
        let picked = lock(&app.ui).choose(&title, &[], &ways)?;
        match picked {
            Some(0) => return through_browser(app, preset),
            Some(1) => {}
            Some(_) => return choose(app),
            None if app.interactive => return Ok(()),
            None => {}
        }
    }
    let mut url = String::new();
    if !preset.places.is_empty() {
        let mut labels: Vec<&str> = preset.places.iter().map(|(label, _)| *label).collect();
        labels.push(BACK);
        let title = format!("Where your {} runs", preset.label);
        let picked = lock(&app.ui).choose(&title, &[], &labels)?;
        if picked == Some(preset.places.len()) {
            return choose(app);
        }
        match picked.and_then(|at| preset.places.get(at)) {
            Some((_, "")) => match lock(&app.ui).text(&address_title(preset))? {
                Some(typed) => url = typed,
                None => return Ok(()),
            },
            Some((_, fixed)) => url = (*fixed).to_string(),
            None if app.interactive => return Ok(()),
            None => {}
        }
    }
    let typed = match typable(app, preset) {
        true => lock(&app.ui).secret(&format!(
            "{} token; it stays hidden (setting {} works too)",
            preset.label, preset.token
        ))?,
        false => None,
    };
    let grant = typed.map(|access| Grant {
        access,
        ..Grant::default()
    });
    connect(app, preset.name, (&url, ""), grant)
}

fn typable<W: Write + Send>(app: &App<W>, preset: &Preset) -> bool {
    let from_variable = |(_, value): &(&str, &str)| value.starts_with('$');
    app.interactive
        && preset.user.is_empty()
        && preset.scheme.is_empty()
        && !preset.headers.iter().any(from_variable)
        && variable(preset.token).is_none()
}

fn address_title(preset: &Preset) -> String {
    format!(
        "Address of your {}, such as {}",
        preset.label, preset.example
    )
}

fn through_browser<W: Write + Send>(app: &mut App<W>, preset: &Preset) -> Result<(), String> {
    if !browsing::ready(app)? {
        return app.screen.notice(&format!(
            "{} through the browser needs the browser extension connected; run /connector again once it is.",
            preset.label
        ));
    }
    let fields = [
        ("name", preset.name),
        ("kind", "browser"),
        ("url", preset.site),
        ("about", preset.browser),
    ];
    let owned = |(key, value): &(&str, &str)| ((*key).to_string(), text(value));
    let entry = Value::Object(fields.iter().map(owned).collect());
    let service = connector::service(&entry, &|_| None)?;
    let mut saved = others(app, preset.name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.borrow_mut();
    services.retain(|each| each.name != preset.name);
    services.push(service);
    drop(services);
    app.screen.notice(&format!(
        "Connected {} through the browser. The agent opens its links in your signed-in session; if the extension was installed just now, start beta again so the browser tools load.",
        preset.label
    ))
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
        Some(2) => return signed(app, &named(&url), &url),
        Some(_) => return choose(app),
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

fn manage<W: Write + Send>(app: &mut App<W>, service: &Service) -> Result<(), String> {
    let detail = match service.kind {
        Kind::Mcp => ("Tools", offered(app, service).map(|found| summary(&found))),
        _ => ("About", Ok(service.about.clone())),
    };
    let status = match (&service.headers, &detail.1) {
        (Err(problem), _) => format!("✗ {problem}"),
        (Ok(_), Err(problem)) => format!("✗ not answering: {problem}"),
        (Ok(_), Ok(_)) => format!("{CONNECTED} connected"),
    };
    let mut fields = vec![
        ("Status", status),
        ("Kind", service.kind.label().to_string()),
        ("Address", service.url.clone()),
    ];
    if let (name, Ok(value)) = detail {
        fields.push((name, value));
    }
    if panel::disconnect(app, &service.name, &fields)? {
        remove(app, &service.name)?;
    }
    match app.interactive {
        true => choose(app),
        false => Ok(()),
    }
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

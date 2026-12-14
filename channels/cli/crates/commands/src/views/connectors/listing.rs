use super::catalog::{Catalog, Preset};
use super::{USAGE, preset, remove, server};
use crate::app::App;
use crate::slash::{CONNECTED, back};
use crate::views::panel;
use builtin::tools::connector::{self, Kind, Service};
use json::Value;
use words::tr;

const NAMED: usize = 8;

fn state(service: &Service) -> String {
    match &service.headers {
        Ok(_) => tr!("ready").to_string(),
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

fn missing(catalog: &Catalog, services: &[Service]) -> Vec<Preset> {
    let connected = |preset: &&Preset| services.iter().any(|each| each.name == preset.name);
    let presets = catalog.presets.iter().filter(|each| !connected(each));
    presets.cloned().collect()
}

fn listed(catalog: &Catalog, services: &[Service]) -> String {
    let mut lines: Vec<String> = services.iter().map(line).collect();
    if lines.is_empty() {
        lines.push(tr!("No service is connected.").to_string());
    }
    let missing = missing(catalog, services);
    let names: Vec<&str> = missing.iter().map(|each| each.name.as_str()).collect();
    if !names.is_empty() {
        lines.push(tr!(
            "Not connected yet: {}. Connect one with /tools add <name>.",
            names.join(", ")
        ));
    }
    lines.push(tr!("Connect an MCP server with {}.", USAGE));
    lines.join("\n")
}

pub fn choose(app: &mut App) -> Result<(), String> {
    let services = app.services.held().clone();
    let presets = missing(&app.catalog, &services);
    let mut names: Vec<String> = services.iter().map(line).collect();
    names.extend(presets.iter().map(|each| tr!("Connect {}", each.label)));
    names.push(tr!("Connect an MCP server").to_string());
    names.push(back().to_string());
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = app.console.pick(tr!("Connectors"), &labels)?;
    let at = match picked {
        Some(at) if at + 1 < labels.len() => at,
        Some(_) => return Ok(()),
        None if app.interactive => return Ok(()),
        None => return app.console.notice(&listed(&app.catalog, &services)),
    };
    if let Some(service) = services.get(at) {
        return manage(app, service);
    }
    match presets.get(at - services.len()) {
        Some(preset) => preset::steps(app, preset, ""),
        None => server::guided(app),
    }
}

pub fn offered(app: &App, service: &Service) -> Result<Vec<String>, String> {
    let tools = connector::offered(app.host.http, service)?;
    let name = |tool: &Value| tool.get("name").and_then(Value::as_str).map(str::to_string);
    Ok(tools.iter().filter_map(name).collect())
}

fn named(tools: &[String]) -> (String, usize) {
    let shown: Vec<&str> = tools.iter().take(NAMED).map(String::as_str).collect();
    (shown.join(", "), tools.len().saturating_sub(NAMED))
}

pub fn summary(tools: &[String]) -> String {
    let (shown, more) = named(tools);
    let more = match more {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("{} tools: {shown}{more}", tools.len())
}

pub fn told(tools: &[String]) -> String {
    let (shown, more) = named(tools);
    match more {
        0 => tr!("{} tools: {}", tools.len(), shown),
        more => tr!("{} tools: {} and {} more", tools.len(), shown, more),
    }
}

fn manage(app: &mut App, service: &Service) -> Result<(), String> {
    let detail = match service.kind {
        Kind::Mcp => (
            tr!("Tools"),
            offered(app, service).map(|found| told(&found)),
        ),
        _ => (tr!("About"), Ok(service.about.clone())),
    };
    let status = match (&service.headers, &detail.1) {
        (Err(problem), _) => format!("✗ {problem}"),
        (Ok(_), Err(problem)) => tr!("✗ not answering: {}", problem),
        (Ok(_), Ok(_)) => format!("{CONNECTED} {}", tr!("connected")),
    };
    let mut fields = vec![
        (tr!("Status"), status),
        (tr!("Kind"), service.kind.label().to_string()),
        (tr!("Address"), service.url.clone()),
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

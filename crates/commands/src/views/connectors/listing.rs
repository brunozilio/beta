use super::catalog::{CATALOG, Preset};
use super::{USAGE, preset, remove, server};
use crate::app::App;
use crate::slash::{CONNECTED, back};
use crate::views::panel;
use builtin::tools::connector::{self, Kind, Service};
use json::Value;

const NAMED: usize = 8;
const CONNECT: &str = "Connect an MCP server";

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
            "Not connected yet: {}. Connect one with /tools add <name>.",
            names.join(", ")
        ));
    }
    lines.push(format!("Connect an MCP server with {USAGE}."));
    lines.join("\n")
}

pub fn choose(app: &mut App) -> Result<(), String> {
    let services = app.services.held().clone();
    let presets = missing(&services);
    let mut names: Vec<String> = services.iter().map(line).collect();
    names.extend(presets.iter().map(|each| format!("Connect {}", each.label)));
    names.push(CONNECT.to_string());
    names.push(back().to_string());
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = app.console.pick("Connectors", &labels)?;
    let at = match picked {
        Some(at) if at + 1 < labels.len() => at,
        Some(_) => return Ok(()),
        None if app.interactive => return Ok(()),
        None => return app.console.notice(&listed(&services)),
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

pub fn summary(tools: &[String]) -> String {
    let shown: Vec<&str> = tools.iter().take(NAMED).map(String::as_str).collect();
    let more = match tools.len() > NAMED {
        true => format!(" and {} more", tools.len() - NAMED),
        false => String::new(),
    };
    format!("{} tools: {}{more}", tools.len(), shown.join(", "))
}

fn manage(app: &mut App, service: &Service) -> Result<(), String> {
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

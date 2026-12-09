use crate::app::App;
use crate::screen::lock;
use builtin::tools::connector::{self, Kind, Service};
use json::Value;
use std::io::Write;

const NAMED: usize = 8;
const USAGE: &str = "/connector add <name> <url> [TOKEN_VARIABLE]";
const CONNECT: &str = "Connect an MCP server";

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => choose(app),
        ["add", name, url] => add(app, name, url, ""),
        ["add", name, url, token] => add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(format!(
            "use /connector to list, {USAGE} to connect an MCP server, or /connector remove <name>"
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

fn choose<W: Write + Send>(app: &mut App<W>) -> Result<(), String> {
    let services = app.services.borrow().clone();
    let mut names: Vec<String> = services.iter().map(line).collect();
    names.push(CONNECT.to_string());
    let labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let picked = lock(&app.ui).pick("Connectors", &labels, Vec::new())?;
    match picked {
        Some(at) if at < services.len() => check(app, &services[at]),
        Some(_) => {
            lock(&app.ui).set_line("/connector add ");
            app.screen.notice(&format!(
                "Type the name, the address and, when the server asks for a token, the name of the environment variable that holds it: {USAGE}"
            ))
        }
        None => {
            names.pop();
            let listed = match names.is_empty() {
                true => "No service is connected.".to_string(),
                false => names.join("\n"),
            };
            app.screen
                .notice(&format!("{listed}\nConnect an MCP server with {USAGE}."))
        }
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
    let mut entry = vec![
        ("name".to_string(), text(name)),
        ("kind".to_string(), text("mcp")),
        ("url".to_string(), text(url)),
    ];
    if !token.is_empty() {
        entry.push(("token".to_string(), text(token)));
    }
    let probe = connector::service(&Value::Object(entry.clone()), &variable)?;
    let tools = offered(app, &probe)?;
    let about = format!("MCP server with {}.", summary(&tools));
    entry.push(("about".to_string(), text(&about)));
    let entry = Value::Object(entry);
    let service = connector::service(&entry, &variable)?;
    let mut saved = others(app, name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.borrow_mut();
    services.retain(|each| each.name != name);
    services.push(service);
    app.screen.notice(&format!(
        "Connected {name}: {}. The agent reaches it with connector_call.",
        summary(&tools)
    ))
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

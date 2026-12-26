mod app_session;
pub mod catalog;
mod connect;
mod gh;
mod handed;
mod listing;
mod preset;
pub mod server;
mod signin;

use crate::app::App;
use crate::console::{Filled, Step};
use builtin::tools::connector::Service;
use builtin::tools::connector::grant;
use json::Value;
use words::tr;

const USAGE: &str = "/tools add <name> <url> [TOKEN_VARIABLE | token | oauth]";

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => listing::choose(app),
        ["add", name] => added(app, name, ""),
        ["add", name, second] if second.contains(['.', ':']) => added(app, name, second),
        ["add", name, token] => connect::add(app, name, "", token),
        ["add", name, url, "oauth"] => server::signed(app, name, url),
        ["add", name, url, "token"] => server::tokened(app, name, url),
        ["add", name, url, token] => connect::add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(tr!(
            "use /tools to list, {} to connect, or /tools remove <name>",
            USAGE
        )),
    }
}

fn added(app: &mut App, name: &str, url: &str) -> Result<(), String> {
    match app.catalog.find(name) {
        Some(preset) if preset.hosted() && !app.interactive => Err(tr!(
            "{} connects by signing in on the browser; open Accounts on the web page and pick it",
            preset.label
        )),
        Some(preset) => preset::steps(app, &preset, url),
        None => connect::add(app, name, url, ""),
    }
}

fn filled(app: &mut App, steps: &[Step]) -> Result<Option<Vec<String>>, String> {
    if steps.is_empty() {
        return Ok(Some(Vec::new()));
    }
    match app.console.form(steps, tr!("Connect"), true)? {
        Filled::Done(answers) => Ok(Some(answers)),
        Filled::Back => listing::choose(app).map(|()| None),
        Filled::Left => Ok(None),
    }
}

pub(crate) fn connecting(
    app: &mut App,
    label: &str,
    work: impl FnOnce(&mut App) -> Result<(), String>,
) -> Result<(), String> {
    let console = app.console;
    let mut work = Some(work);
    let mut outcome = Ok(());
    let title = tr!("Connect {}", label);
    let checking = tr!("Checking the address and the credentials");
    console.loading(&title, checking, &mut || {
        if let Some(work) = work.take() {
            outcome = work(app);
        }
    })?;
    outcome
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn others(app: &App, name: &str) -> Vec<Value> {
    let named = |each: &&Value| each.get("name").and_then(Value::as_str) != Some(name);
    let listed = crate::switches::connectors(&app.session);
    listed.iter().filter(named).cloned().collect()
}

fn fits(app: &App, entry: &Value) -> Result<(), String> {
    let name = entry.get("name").and_then(Value::as_str).unwrap_or("");
    let all = crate::switches::connectors(&app.session);
    let before = all
        .iter()
        .find(|each| each.get("name").and_then(Value::as_str) == Some(name));
    app.services.grants().fits(entry, before)
}

pub fn save(app: &mut App, entry: Value, service: Service) -> Result<(), String> {
    let mut saved = others(app, &service.name);
    saved.push(entry);
    crate::switches::set_connectors(&mut app.session, saved)?;
    app.services.brought(&service.name);
    let mut services = app.services.held();
    services.retain(|each| each.name != service.name);
    services.push(service);
    Ok(())
}

pub fn remove(app: &mut App, name: &str) -> Result<(), String> {
    let known = app.services.held().iter().any(|each| each.name == name);
    if !known {
        return Err(tr!(
            "there is no connector named {}; list them with /tools",
            name
        ));
    }
    let kept = others(app, name);
    crate::switches::set_connectors(&mut app.session, kept)?;
    grant::keep(app.host.lent.vault, name, None)?;
    app.services.held().retain(|each| each.name != name);
    app.console.brief(&tr!("Removed the connector {}.", name))
}

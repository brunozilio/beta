mod app_session;
pub(crate) mod catalog;
mod connect;
mod handed;
mod listing;
mod preset;
pub mod server;
mod signin;

pub use catalog::secrets;

use crate::app::App;
use crate::console::{Filled, Step};
use builtin::tools::connector::Service;
use builtin::tools::connector::grant;
use json::Value;

const CONNECT: &str = "Connect";
const CHECKING: &str = "Checking the address and the credentials";
const USAGE: &str = "/tools add <name> <url> [TOKEN_VARIABLE | oauth]";

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => listing::choose(app),
        ["add", name] => added(app, name, ""),
        ["add", name, second] if second.contains(['.', ':']) => added(app, name, second),
        ["add", name, token] => connect::add(app, name, "", token),
        ["add", name, url, "oauth"] => server::signed(app, name, url),
        ["add", name, url, token] => connect::add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(format!(
            "use /tools to list, {USAGE} to connect, or /tools remove <name>"
        )),
    }
}

fn added(app: &mut App, name: &str, url: &str) -> Result<(), String> {
    match catalog::find(name) {
        Some(preset) => preset::steps(app, preset, url)?,
        None => connect::add(app, name, url, "")?,
    }
    crate::views::watch::offer(app, name)
}

fn filled(app: &mut App, steps: &[Step]) -> Result<Option<Vec<String>>, String> {
    match app.console.form(steps, CONNECT, true)? {
        Filled::Done(answers) => Ok(Some(answers)),
        Filled::Back => listing::choose(app).map(|()| None),
        Filled::Left => Ok(None),
    }
}

fn connecting(
    app: &mut App,
    label: &str,
    work: impl FnOnce(&mut App) -> Result<(), String>,
) -> Result<(), String> {
    let console = app.console;
    let mut work = Some(work);
    let mut outcome = Ok(());
    let title = format!("Connect {label}");
    console.loading(&title, CHECKING, &mut || {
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
    let kept = app.session.connectors().iter().filter(named);
    kept.cloned().collect()
}

pub fn save(app: &mut App, entry: Value, service: Service) -> Result<(), String> {
    let mut saved = others(app, &service.name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.held();
    services.retain(|each| each.name != service.name);
    services.push(service);
    Ok(())
}

pub fn remove(app: &mut App, name: &str) -> Result<(), String> {
    let known = app.services.held().iter().any(|each| each.name == name);
    if !known {
        return Err(format!(
            "there is no connector named {name}; list them with /tools"
        ));
    }
    let kept = others(app, name);
    app.session.set_connectors(kept)?;
    grant::keep(app.host.vault, name, None)?;
    app.services.held().retain(|each| each.name != name);
    app.console.brief(&format!("Removed the connector {name}."))
}

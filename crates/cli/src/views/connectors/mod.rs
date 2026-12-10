mod catalog;
mod connect;
mod listing;
mod preset;
pub mod server;
mod signin;

pub use catalog::secrets;

use crate::app::App;
use builtin::tools::connector::Service;
use builtin::tools::connector::grant;
use json::Value;
use std::io::Write;

const USAGE: &str = "/connector add <name> <url> [TOKEN_VARIABLE | oauth]";

pub fn handle<W: Write + Send>(app: &mut App<W>, args: &str) -> Result<(), String> {
    let words: Vec<&str> = args.split_whitespace().collect();
    match words.as_slice() {
        [] => listing::choose(app),
        ["add", name] => match catalog::find(name) {
            Some(preset) => preset::steps(app, preset),
            None => connect::add(app, name, "", ""),
        },
        ["add", name, second] if second.contains(['.', ':']) => connect::add(app, name, second, ""),
        ["add", name, token] => connect::add(app, name, "", token),
        ["add", name, url, "oauth"] => server::signed(app, name, url),
        ["add", name, url, token] => connect::add(app, name, url, token),
        ["remove", name] => remove(app, name),
        _ => Err(format!(
            "use /connector to list, {USAGE} to connect, or /connector remove <name>"
        )),
    }
}

pub fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|found| !found.is_empty())
}

pub fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn others<W: Write + Send>(app: &App<W>, name: &str) -> Vec<Value> {
    let named = |each: &&Value| each.get("name").and_then(Value::as_str) != Some(name);
    let kept = app.session.connectors().iter().filter(named);
    kept.cloned().collect()
}

pub fn save<W: Write + Send>(
    app: &mut App<W>,
    entry: Value,
    service: Service,
) -> Result<(), String> {
    let mut saved = others(app, &service.name);
    saved.push(entry);
    app.session.set_connectors(saved)?;
    let mut services = app.services.held();
    services.retain(|each| each.name != service.name);
    services.push(service);
    Ok(())
}

pub fn remove<W: Write + Send>(app: &mut App<W>, name: &str) -> Result<(), String> {
    let known = app.services.held().iter().any(|each| each.name == name);
    if !known {
        return Err(format!(
            "there is no connector named {name}; list them with /connector"
        ));
    }
    let kept = others(app, name);
    app.session.set_connectors(kept)?;
    let store = grant::store(&app.session.config_path());
    grant::keep(app.host.files, &store, name, None)?;
    app.services.held().retain(|each| each.name != name);
    app.screen.brief(&format!("Removed the connector {name}."))
}

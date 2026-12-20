use crate::app::App;
use crate::console::{Filled, Step};
use json::Value;
use words::tr;

pub const KEPT: &str = "cloud";
pub const ADDRESS: &str = "address";
const LOCAL: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

fn refused() -> String {
    tr!("type the address of the server, such as https://beta.example.com").to_string()
}

pub fn address(given: &str) -> Result<String, String> {
    let given = given.trim();
    let (scheme, host) = given.split_once("://").unwrap_or(("https", given));
    let host = host.trim_end_matches('/');
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-:[]".contains(c);
    if host.is_empty() || !host.chars().all(plain) {
        return Err(refused());
    }
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => (name, port.parse::<u16>().is_ok()),
        _ => (host, true),
    };
    if name.is_empty() || !port {
        return Err(refused());
    }
    match scheme {
        "https" => {}
        "http" if LOCAL.contains(&name) => {}
        "http" => {
            return Err(tr!(
                "{} has no https, so what you type would cross the network in the open; use an https address",
                host
            ));
        }
        _ => return Err(refused()),
    }
    Ok(format!("{scheme}://{}", host.to_ascii_lowercase()))
}

fn remembered(app: &App) -> Vec<(String, String)> {
    let kept = app.host.lent.vault.get(KEPT).ok().flatten();
    let address = kept.as_ref().and_then(|kept| kept.get(ADDRESS));
    let address = address.and_then(Value::as_str).map(str::to_string);
    address
        .into_iter()
        .map(|each| (each.clone(), each))
        .collect()
}

fn typed(app: &App) -> Result<Option<String>, String> {
    if !app.interactive {
        return Err(refused());
    }
    let step = Step {
        header: tr!("Server").to_string(),
        title: tr!("Address of the server").to_string(),
        fills: remembered(app),
        ..Step::default()
    };
    match app.console.form(&[step], tr!("Connect"), false)? {
        Filled::Done(answers) => Ok(answers.into_iter().next()),
        Filled::Back | Filled::Left => Ok(None),
    }
}

pub fn connect(app: &mut App, args: &str) -> Result<(), String> {
    let given = match args.trim() {
        "" => typed(app)?,
        given => Some(given.to_string()),
    };
    match given {
        Some(given) => app.remote.connect(&address(&given)?),
        None => Ok(()),
    }
}

pub fn disconnect(app: &mut App) -> Result<(), String> {
    app.remote.disconnect()
}

#[cfg(test)]
mod tests;

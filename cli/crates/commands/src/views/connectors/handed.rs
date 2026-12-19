use super::catalog::{Handed, Preset};
use super::connect::{self, Secret};
use super::connecting;
use super::signin::parts;
use crate::Host;
use crate::app::App;
use builtin::ai_providers::support::oauth::form;
use json::Value;
use sdk::ports::Handoff;
use words::tr;

pub fn signed(app: &mut App, preset: &Preset, handed: &Handed, base: &str) -> Result<(), String> {
    let base = base.trim().trim_end_matches('/').to_string();
    let host = app.host;
    let mut token = None;
    let title = tr!("Connect {}", preset.label);
    let finished = app.console.signing(&title, host.lent.callback, &mut || {
        token = Some(taken(host, handed, &base));
    });
    app.console.withdraw()?;
    let (true, Some(token)) = (finished?, token) else {
        return Ok(());
    };
    let values = vec![(preset.token.to_string(), token?)];
    connecting(app, &preset.label, |app| {
        connect::connect(app, &preset.name, (&base, ""), Secret::Kept(values))
    })
}

pub fn handoff(handed: &Handed, base: &str) -> Handoff {
    Handoff {
        origin: parts(base).0.to_string(),
        status: handed.status.to_string(),
        told: handed.told.replace("{name}", sys::brand::name()),
        path: handed.path.to_string(),
    }
}

pub fn opened(handed: &Handed, base: &str, port: u16) -> String {
    let (name, port_name) = &handed.query;
    let port = port.to_string();
    let query = form(&[(name.as_str(), sys::brand::name()), (port_name, &port)]);
    format!("{base}{}?{query}", handed.opens)
}

pub fn token(handed: &Handed, body: &str) -> Result<String, String> {
    let answer = json::parse(body).unwrap_or(Value::Null);
    let found = answer
        .get(&handed.field)
        .and_then(Value::as_str)
        .map(str::trim);
    let found = found.filter(|token| !token.is_empty() && !token.contains(char::is_whitespace));
    found
        .map(str::to_string)
        .ok_or_else(|| tr!("the page handed over no token; connect again").to_string())
}

fn taken(host: &Host, handed: &Handed, base: &str) -> Result<String, String> {
    let (from, to) = handed.ports;
    let listened = (from..=to).find_map(|port| host.lent.callback.listen(port, &handed.path).ok());
    let listened = listened.ok_or_else(|| {
        tr!(
            "the ports {} to {} are all taken on this computer; close what uses them and connect again",
            from,
            to
        )
    })?;
    host.lent
        .browser
        .open(&opened(handed, base, listened.port), None)?;
    let body = host
        .lent
        .callback
        .handed(listened.listener, &handoff(handed, base))?;
    token(handed, &body)
}

#[cfg(test)]
mod tests;

use super::read::{check, fields, list, pairs, secure, text, variable};
use super::{AppSession, Handed, Signin};
use json::Value;

fn port(value: &Value, at: usize) -> Result<u16, String> {
    let found = value.get("ports").and_then(Value::as_array);
    let found = found
        .and_then(|ports| ports.get(at))
        .and_then(Value::as_f64);
    let found = found.filter(|port| port.fract() == 0.0 && (1.0..=65535.0).contains(port));
    found
        .map(|port| port as u16)
        .ok_or_else(|| "its sign-in names two ports from 1 to 65535".to_string())
}

fn handed(value: &Value) -> Result<Handed, String> {
    let query = list(value, "query")?;
    let query = |at: usize| query.get(at).and_then(Value::as_str).unwrap_or("");
    let found = Handed {
        ports: (port(value, 0)?, port(value, 1)?),
        opens: text(value, "opens")?,
        query: (query(0).to_string(), query(1).to_string()),
        status: text(value, "status")?,
        told: text(value, "told")?,
        path: text(value, "path")?,
        field: text(value, "field")?,
    };
    let paths = [&found.opens, &found.status, &found.path];
    check(
        found.ports.0 <= found.ports.1,
        "its ports go from low to high",
    )?;
    check(
        paths.iter().all(|path| path.starts_with('/')),
        "its sign-in paths start with /",
    )?;
    let told = json::parse(&found.told.replace("{name}", "x"));
    check(told.is_ok(), "what its sign-in tells the page is JSON")?;
    Ok(found)
}

fn session(value: &Value) -> Result<AppSession, String> {
    let read = |key: &str| text(value, key);
    let found = AppSession {
        site: read("site")?,
        start: read("start")?,
        asked: read("asked")?,
        grant: read("grant")?,
        caught: read("caught")?,
        redeem: read("redeem")?,
        state: read("state")?,
        user: read("user")?,
        renames: pairs(value, "renames", ("pattern", "name"))?,
        key: read("key")?,
        headers: fields(value, "headers")?,
    };
    check(secure(&found.site), "its sign-in site starts with https://")?;
    check(
        variable(&found.key),
        "its session key is a variable in capitals",
    )?;
    let sent = found.headers.iter().map(|(_, value)| value.as_str());
    let named = sent.filter_map(|value| value.strip_prefix('$'));
    check(
        named.into_iter().all(|key| key == found.key),
        "its session headers name only its session key",
    )?;
    let ids = [&found.grant, &found.caught];
    check(
        ids.iter().all(|path| path.contains("{id}")),
        "its grant paths hold {id}",
    )?;
    Ok(found)
}

pub(super) fn signin(value: &Value) -> Result<Signin, String> {
    let Some(found) = value.get("signin").filter(|found| **found != Value::Null) else {
        return Ok(Signin::None);
    };
    match text(found, "kind")?.as_str() {
        "mcp" => {
            let servers = pairs(found, "servers", ("api", "mcp"))?;
            let safe = servers.iter().all(|(_, url)| secure(url));
            check(safe, "its MCP servers start with https://")?;
            Ok(Signin::Mcp(servers))
        }
        "handed" => handed(found).map(Signin::Handed),
        "session" => session(found).map(Signin::Session),
        "gh" => Ok(Signin::Gh),
        other => Err(format!(
            "its sign-in is `{other}`; use mcp, handed, session or gh"
        )),
    }
}

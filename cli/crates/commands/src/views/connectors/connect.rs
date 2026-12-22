use super::catalog::Preset;
use super::listing::{offered, summary, told};
use super::server::addressed;
use super::{USAGE, save, text};
use crate::app::App;
use builtin::tools::connector::grant::{self, Grant};
use builtin::tools::connector::kept::{self, Kept, Values};
use builtin::tools::connector::{self, Service};
use json::Value;
use sdk::ports::Environment;
use words::tr;

pub enum Secret {
    Open,
    Grant(Grant),
    Kept(Values),
}

impl Secret {
    fn auth(&self) -> Option<&'static str> {
        match self {
            Secret::Open => None,
            Secret::Grant(_) => Some("grant"),
            Secret::Kept(_) => Some("kept"),
        }
    }

    fn grant(&self) -> Option<Grant> {
        match self {
            Secret::Grant(grant) => Some(grant.clone()),
            _ => None,
        }
    }

    fn values(&self) -> Values {
        match self {
            Secret::Kept(values) => values.clone(),
            _ => Vec::new(),
        }
    }
}

type Named<'a> = (&'a str, Option<&'a Preset>);

fn entry(
    (name, preset): Named,
    url: &str,
    token: &str,
    env: &dyn Environment,
) -> Result<Vec<(String, Value)>, String> {
    let url = match (url, preset) {
        ("", Some(preset)) if !preset.url.is_empty() => preset.url.as_str(),
        ("", Some(preset)) => {
            return Err(tr!(
                "give the address of your {}: /tools add {} {}",
                preset.label,
                name,
                preset.example
            ));
        }
        ("", None) => {
            return Err(tr!("give the address of the MCP server: {}", USAGE));
        }
        (url, _) => url,
    };
    let token = match (token, preset) {
        ("", Some(preset)) => preset.token.as_str(),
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
    let user = env.var(&preset.user).is_some_and(|user| !user.is_empty());
    if signed || user {
        entry.push(("user", &preset.user));
    }
    let given = [("header", &preset.header), ("scheme", &preset.scheme)];
    let given = given.into_iter().filter(|(_, value)| !value.is_empty());
    entry.extend(given.map(|(key, value)| (key, value.as_str())));
    entry.push(("about", &preset.about));
    let mut entry: Vec<(String, Value)> = entry.into_iter().map(owned).collect();
    if !preset.headers.is_empty() {
        let pair = |(key, value): &(String, String)| (key.clone(), text(value));
        let headers = preset.headers.iter().map(pair).collect();
        entry.push(("headers".to_string(), Value::Object(headers)));
    }
    Ok(entry)
}

pub fn add(app: &mut App, name: &str, url: &str, token: &str) -> Result<(), String> {
    connect(app, name, (url, token), Secret::Open)
}

fn wire<'a>(app: &'a App) -> connector::Wire<'a> {
    connector::Wire {
        http: app.host.http,
        clock: app.host.clock,
        random: app.host.random,
        signers: app.services.signers(),
    }
}

fn refusal(name: &str, refused: &str, why: &str) -> String {
    let denied = ["answered 401", "answered 403"]
        .iter()
        .any(|code| why.contains(code));
    match (denied, refused) {
        (false, _) => tr!("{} did not answer: {}", name, why),
        (true, "") => tr!(
            "{} did not accept the credentials; check them and connect again. {}",
            name,
            why
        ),
        (true, refused) => format!("{refused} {why}"),
    }
}

fn reached(
    app: &App,
    (name, preset): Named,
    probe: &Service,
) -> Result<(String, Option<String>), String> {
    let Some(preset) = preset else {
        let tools = offered(app, probe)?;
        let said = tr!(
            "Connected {}: {}. The agent reaches it with ConnectorCall.",
            name,
            told(&tools)
        );
        let about = format!("MCP server with {}.", summary(&tools));
        return Ok((said, Some(about)));
    };
    for (path, refused) in &preset.probes {
        let refused = match refused.as_str() {
            "" => String::new(),
            refused => words::translate(refused),
        };
        connector::reach(&wire(app), probe, path).map_err(|why| refusal(name, &refused, &why))?;
    }
    let said = tr!(
        "Connected {}. The agent reaches it with ConnectorGet and ConnectorPost.",
        name
    );
    Ok((said, None))
}

fn prepared(
    app: &App,
    named: Named,
    (url, token): (&str, &str),
    secret: &Secret,
) -> Result<(Vec<(String, Value)>, Service), String> {
    let plain =
        |letter: char| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_';
    if !token.chars().all(plain) {
        return Err(tr!(
            "a token typed here stays on the screen; give the name of the environment variable that holds it, such as JIRA_TOKEN"
        )
        .to_string());
    }
    let env = Kept {
        env: app.host.env,
        values: secret.values(),
    };
    let mut entry = entry(named, &addressed(url), token, &env)?;
    entry.extend(routes(named.1, &addressed(url)));
    let auth = secret.auth().map(|auth| ("auth".to_string(), text(auth)));
    entry.extend(auth);
    let mut probe = connector::service(&Value::Object(entry.clone()), &env)?;
    probe.grant = secret.grant();
    Ok((entry, probe))
}

fn routes(preset: Option<&Preset>, url: &str) -> Option<(String, Value)> {
    let preset = preset.filter(|preset| !preset.gateway.is_empty())?;
    let cloud = url.strip_prefix(preset.gateway.trim_end_matches('/'))?;
    let cloud = cloud.strip_prefix('/')?.trim_end_matches('/');
    if preset.routes.is_empty() || cloud.is_empty() || cloud.contains('/') {
        return None;
    }
    let each = |(prefix, base): &(String, String)| {
        let base = base.trim_end_matches('/');
        (prefix.clone(), text(&format!("{base}/{cloud}")))
    };
    let routes = preset.routes.iter().map(each).collect();
    Some(("routes".to_string(), Value::Object(routes)))
}

pub fn accepted(app: &App, name: &str, url: &str, secret: &Secret) -> bool {
    let preset = app.catalog.find(name);
    let first = preset.as_ref().and_then(|preset| preset.probes.first());
    let Some((path, _)) = first else {
        return false;
    };
    let named = (name, preset.as_ref());
    let Ok((_, probe)) = prepared(app, named, (url, ""), secret) else {
        return false;
    };
    connector::reach(&wire(app), &probe, path).is_ok()
}

pub fn connect(
    app: &mut App,
    name: &str,
    given: (&str, &str),
    secret: Secret,
) -> Result<(), String> {
    let said = connected(app, name, given, secret)?;
    app.console.brief(&said)
}

pub fn mcp(app: &mut App, name: &str, url: &str, secret: Secret) -> Result<(), String> {
    let said = joined(app, (name, None), (url, ""), secret)?;
    app.console.brief(&said)
}

pub fn connected(
    app: &mut App,
    name: &str,
    given: (&str, &str),
    secret: Secret,
) -> Result<String, String> {
    let preset = app.catalog.find(name);
    if let Some(hosted) = preset.as_ref().filter(|preset| preset.hosted()) {
        return joined(app, (name, None), (hosted.at(given.0), given.1), secret);
    }
    joined(app, (name, preset.as_ref()), given, secret)
}

fn joined(
    app: &mut App,
    named: Named,
    given: (&str, &str),
    secret: Secret,
) -> Result<String, String> {
    let (host, name) = (app.host, named.0);
    let (mut entry, probe) = prepared(app, named, given, &secret)?;
    let (said, about) = reached(app, named, &probe)?;
    entry.extend(about.map(|about| ("about".to_string(), text(&about))));
    let entry = Value::Object(entry);
    let env = Kept {
        env: host.env,
        values: secret.values(),
    };
    let mut service = connector::service(&entry, &env)?;
    service.grant = secret.grant();
    match &secret {
        Secret::Kept(values) => kept::keep(host.lent.vault, name, values)?,
        _ => grant::keep(host.lent.vault, name, service.grant.as_ref())?,
    }
    save(app, entry, service)?;
    app.console.note("sign in", &[("connector", name)]);
    Ok(said)
}

pub fn session(
    app: &mut App,
    preset: &Preset,
    headers: &[(String, String)],
    values: Values,
) -> Result<(), String> {
    let owned = |(key, value): (&str, &str)| (key.to_string(), text(value));
    let fields = [
        ("name", preset.name.as_str()),
        ("kind", "rest"),
        ("url", &preset.url),
        ("auth", "kept"),
        ("about", &preset.about),
    ];
    let mut entry: Vec<(String, Value)> = fields.into_iter().map(owned).collect();
    let sent = headers
        .iter()
        .map(|(key, value)| owned((key, value)))
        .collect();
    entry.push(("headers".to_string(), Value::Object(sent)));
    let entry = Value::Object(entry);
    let env = Kept {
        env: app.host.env,
        values: values.clone(),
    };
    let service = connector::service(&entry, &env)?;
    kept::keep(app.host.lent.vault, &preset.name, &values)?;
    save(app, entry, service)?;
    app.console.note("sign in", &[("connector", &preset.name)]);
    Ok(())
}

#[cfg(test)]
mod tests;

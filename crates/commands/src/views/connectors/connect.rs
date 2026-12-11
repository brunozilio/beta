use super::catalog::{self, Preset};
use super::listing::{offered, summary, told};
use super::server::addressed;
use super::{USAGE, save, text};
use crate::app::App;
use builtin::tools::connector::grant::{self, Grant};
use builtin::tools::connector::kept::{self, Kept, Values};
use builtin::tools::connector::{self, Service};
use json::Value;
use sdk::ports::Environment;
use sys::tr;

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

type Named<'a> = (&'a str, Option<&'static Preset>);

fn entry(
    (name, preset): Named,
    url: &str,
    token: &str,
    env: &dyn Environment,
) -> Result<Vec<(String, Value)>, String> {
    let url = match (url, preset) {
        ("", Some(preset)) if !preset.url.is_empty() => preset.url,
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
        ("", Some(preset)) => preset.token,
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
    let user = env.var(preset.user).is_some_and(|user| !user.is_empty());
    if signed || user {
        entry.push(("user", preset.user));
    }
    let given = [("header", preset.header), ("scheme", preset.scheme)];
    entry.extend(given.into_iter().filter(|(_, value)| !value.is_empty()));
    entry.push(("about", preset.about));
    let mut entry: Vec<(String, Value)> = entry.into_iter().map(owned).collect();
    if !preset.headers.is_empty() {
        let headers = preset.headers.iter().copied().map(owned).collect();
        entry.push(("headers".to_string(), Value::Object(headers)));
    }
    Ok(entry)
}

pub fn add(app: &mut App, name: &str, url: &str, token: &str) -> Result<(), String> {
    connect(app, name, (url, token), Secret::Open)
}

fn wire<'a>(app: &App<'a>) -> connector::Wire<'a> {
    connector::Wire {
        http: app.host.http,
        clock: app.host.clock,
        random: app.host.random,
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
            "Connected {}: {}. The agent reaches it with connector_call.",
            name,
            told(&tools)
        );
        let about = format!("MCP server with {}.", summary(&tools));
        return Ok((said, Some(about)));
    };
    for (path, refused) in preset.probes {
        connector::reach(&wire(app), probe, path).map_err(|why| refusal(name, refused(), &why))?;
    }
    let said = tr!(
        "Connected {}. The agent reaches it with connector_get and connector_post.",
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
    let auth = secret.auth().map(|auth| ("auth".to_string(), text(auth)));
    entry.extend(auth);
    let mut probe = connector::service(&Value::Object(entry.clone()), &env)?;
    probe.grant = secret.grant();
    Ok((entry, probe))
}

pub fn accepted(app: &App, name: &str, url: &str, secret: &Secret) -> bool {
    let first = catalog::find(name).and_then(|preset| preset.probes.first());
    let Some((path, _)) = first else {
        return false;
    };
    let named = (name, catalog::find(name));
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
    joined(app, (name, catalog::find(name)), given, secret)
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
        Secret::Kept(values) => kept::keep(host.vault, name, values)?,
        _ => grant::keep(host.vault, name, service.grant.as_ref())?,
    }
    save(app, entry, service)?;
    Ok(said)
}

pub fn session(
    app: &mut App,
    preset: &Preset,
    headers: &[(&str, &str)],
    values: Values,
) -> Result<(), String> {
    let owned = |(key, value): (&str, &str)| (key.to_string(), text(value));
    let fields = [
        ("name", preset.name),
        ("kind", "rest"),
        ("url", preset.url),
        ("auth", "kept"),
        ("about", preset.about),
    ];
    let mut entry: Vec<(String, Value)> = fields.into_iter().map(owned).collect();
    let sent = headers.iter().copied().map(owned).collect();
    entry.push(("headers".to_string(), Value::Object(sent)));
    let entry = Value::Object(entry);
    let env = Kept {
        env: app.host.env,
        values: values.clone(),
    };
    let service = connector::service(&entry, &env)?;
    kept::keep(app.host.vault, preset.name, &values)?;
    save(app, entry, service)
}

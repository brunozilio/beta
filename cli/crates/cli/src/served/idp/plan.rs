use super::super::directory::provisioning;
use super::super::kept::{self, Changes};
use json::Value;
use sdk::ports::Random;
use std::path::Path;

const LONGEST: usize = 2048;
const SECRET: usize = 4096;
const ROWS: usize = 200;
const TOKEN: usize = 43;
const KINDS: [&str; 3] = ["none", "oidc", "saml"];
const KNOWN: [&str; 9] = [
    "issuer", "client", "secret", "scopes", "groups", "roles", "everyone", "hours", "saml",
];

pub struct Planned {
    pub user: Value,
    pub changes: Changes,
    pub token: Option<String>,
}

fn field(given: &Value, name: &str) -> Result<Option<String>, String> {
    match given.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            let text = text.trim();
            if text.chars().count() > LONGEST || text.chars().any(char::is_control) {
                return Err(format!(
                    "{name} must be one line of up to {LONGEST} characters"
                ));
            }
            Ok((!text.is_empty()).then(|| text.to_string()))
        }
        Some(_) => Err(format!("{name} must be text")),
    }
}

fn set(fields: &mut Vec<(String, Value)>, name: &str, value: Option<Value>) {
    let at = fields.iter().position(|(each, _)| each == name);
    match (at, value) {
        (Some(at), Some(value)) => fields[at].1 = value,
        (None, Some(value)) => fields.push((name.to_string(), value)),
        (Some(at), None) => {
            fields.remove(at);
        }
        (None, None) => {}
    }
}

fn texts(given: &Value, names: &[&str], into: &mut Vec<(String, Value)>) -> Result<(), String> {
    for name in names {
        set(into, name, field(given, name)?.map(Value::String));
    }
    Ok(())
}

fn roles(given: &Value) -> Result<Value, String> {
    let rows = match given.get("roles") {
        None | Some(Value::Null) => &[][..],
        Some(Value::Array(rows)) if rows.len() <= ROWS => rows.as_slice(),
        _ => {
            return Err(format!(
                "roles must be a list of up to {ROWS} groups, each with a role"
            ));
        }
    };
    let mut kept: Vec<(String, Value)> = Vec::new();
    for row in rows {
        let group = field(row, "group")?.ok_or("each role needs the group it is given to")?;
        if kept.iter().any(|(each, _)| *each == group) {
            return Err(format!("{group} is listed twice; keep one role for it"));
        }
        let role = field(row, "role")?.unwrap_or_default();
        kept.push((group, Value::String(role)));
    }
    Ok(Value::Object(kept))
}

fn secret(
    named: Option<String>,
    given: &Value,
    changes: &mut Changes,
) -> Result<Option<String>, String> {
    let value = match given.get("secret") {
        None => return Ok(named),
        Some(Value::Null) => {
            changes.extend(named.map(|name| (name, None)));
            return Ok(None);
        }
        Some(Value::String(value)) => value.trim(),
        Some(_) => return Err("secret must be text".to_string()),
    };
    if value.is_empty() || value.len() > SECRET || value.chars().any(char::is_control) {
        return Err(format!(
            "the client secret must be one line of up to {SECRET} characters"
        ));
    }
    let name = named.unwrap_or_else(|| sys::brand::variable("SSO_SECRET"));
    changes.push((name.clone(), Some(value.to_string())));
    Ok(Some(name))
}

fn sso(old: Option<&Value>, given: &Value, changes: &mut Changes) -> Result<Option<Value>, String> {
    if given.get("kind").is_none() {
        return Ok(old.cloned());
    }
    let named = old.and_then(|old| field(old, "secret").ok().flatten());
    let kind = field(given, "kind")?.unwrap_or_default();
    if !KINDS.contains(&kind.as_str()) {
        return Err("kind must be none, oidc or saml".to_string());
    }
    let fields = old.and_then(Value::as_object).unwrap_or_default().iter();
    let mut fields: Vec<(String, Value)> = fields
        .filter(|(name, _)| !KNOWN.contains(&name.as_str()))
        .cloned()
        .collect();
    match kind.as_str() {
        "oidc" => {
            texts(
                given,
                &["issuer", "client", "scopes", "groups"],
                &mut fields,
            )?;
            set(
                &mut fields,
                "secret",
                secret(named, given, changes)?.map(Value::String),
            );
        }
        _ => {
            changes.extend(named.map(|name| (name, None)));
            if kind == "none" {
                return Ok(None);
            }
            let mut saml = Vec::new();
            texts(given, &["metadata", "entity", "groups"], &mut saml)?;
            fields.push(("saml".to_string(), Value::Object(saml)));
        }
    }
    set(&mut fields, "roles", Some(roles(given)?));
    set(
        &mut fields,
        "everyone",
        field(given, "everyone")?.map(Value::String),
    );
    let hours = match given.get("hours") {
        None | Some(Value::Null) => None,
        Some(Value::Number(hours)) => Some(Value::Number(*hours)),
        Some(_) => return Err("hours must be a number".to_string()),
    };
    set(&mut fields, "hours", hours);
    Ok(Some(Value::Object(fields)))
}

fn directory(
    home: &Path,
    user: &Value,
    given: &Value,
    made: (&dyn Random, &mut Planned),
) -> Result<Option<String>, String> {
    let (random, planned) = made;
    let named = provisioning(user);
    match given.get("directory") {
        None => Ok(named),
        Some(Value::Bool(false)) => {
            planned.changes.extend(named.map(|name| (name, None)));
            Ok(None)
        }
        Some(Value::Bool(true)) => {
            let name = named.unwrap_or_else(|| sys::brand::variable("SCIM_TOKEN"));
            if kept::secret(home, &name).is_none() {
                let token = random.token(TOKEN);
                planned.changes.push((name.clone(), Some(token.clone())));
                planned.token = Some(token);
            }
            Ok(Some(name))
        }
        Some(_) => Err("directory must be true or false".to_string()),
    }
}

pub fn placed(user: &Value, sso: Option<Value>, scim: Option<String>) -> Value {
    let mut server = user
        .get("server")
        .and_then(Value::as_object)
        .unwrap_or_default()
        .to_vec();
    set(&mut server, "sso", sso);
    set(&mut server, "scim", scim.map(Value::String));
    let mut fields = user.as_object().unwrap_or_default().to_vec();
    set(&mut fields, "server", Some(Value::Object(server)));
    Value::Object(fields)
}

pub fn plan(
    home: &Path,
    user: &Value,
    given: &Value,
    random: &dyn Random,
) -> Result<Planned, String> {
    let mut planned = Planned {
        user: Value::Null,
        changes: Vec::new(),
        token: None,
    };
    let old = user.get("server").and_then(|server| server.get("sso"));
    let sso = sso(old, given, &mut planned.changes)?;
    let scim = directory(home, user, given, (random, &mut planned))?;
    planned.user = placed(user, sso, scim);
    Ok(planned)
}

pub fn token(user: &Value, random: &dyn Random) -> Result<Planned, String> {
    let name = provisioning(user).ok_or("turn the directory on first")?;
    let token = random.token(TOKEN);
    Ok(Planned {
        user: user.clone(),
        changes: vec![(name, Some(token.clone()))],
        token: Some(token),
    })
}

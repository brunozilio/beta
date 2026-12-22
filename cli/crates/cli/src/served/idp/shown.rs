use super::super::directory::provisioning;
use super::super::kept;
use super::super::settings::settings;
use super::super::site::variable;
use json::Value;
use std::path::Path;

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn text<'a>(from: Option<&'a Value>, name: &str) -> &'a str {
    let found = from.and_then(|from| from.get(name));
    found.and_then(Value::as_str).unwrap_or_default()
}

fn named(text: &str) -> Value {
    match text {
        "" => Value::Null,
        text => string(text),
    }
}

fn whence(home: &Path, name: &str) -> &'static str {
    if name.is_empty() {
        return "";
    }
    if kept::kept(home, name).is_some() {
        return "kept";
    }
    match variable(name) {
        Some(_) => "variable",
        None => "",
    }
}

fn roles(sso: Option<&Value>) -> Value {
    let found = sso
        .and_then(|sso| sso.get("roles"))
        .and_then(Value::as_object);
    let row = |(group, role): &(String, Value)| {
        Value::Object(vec![
            ("group".to_string(), string(group)),
            (
                "role".to_string(),
                string(role.as_str().unwrap_or_default()),
            ),
        ])
    };
    Value::Array(found.unwrap_or_default().iter().map(row).collect())
}

fn places(url: Option<&str>) -> Value {
    let Some(url) = url else {
        return Value::Null;
    };
    let paths = [
        ("back", "/api/sso/back"),
        ("metadata", "/api/sso/metadata"),
        ("saml", "/api/sso/saml"),
        ("scim", "/scim/v2"),
    ];
    let at = |(name, path): (&str, &str)| (name.to_string(), string(&format!("{url}{path}")));
    Value::Object(paths.into_iter().map(at).collect())
}

fn directory(home: &Path, user: &Value) -> Value {
    let name = provisioning(user).unwrap_or_default();
    Value::Object(vec![
        ("on".to_string(), Value::Bool(!name.is_empty())),
        ("tokenFrom".to_string(), string(whence(home, &name))),
        ("tokenName".to_string(), named(&name)),
    ])
}

pub fn shown(home: &Path, user: &Value) -> Value {
    let sso = user.get("server").and_then(|server| server.get("sso"));
    let saml = sso.and_then(|sso| sso.get("saml"));
    let kind = match (sso, saml) {
        (None, _) => "none",
        (_, Some(_)) => "saml",
        _ => "oidc",
    };
    let groups = text(saml.or(sso), "groups");
    let secret = text(sso, "secret");
    let hours = sso.and_then(|sso| sso.get("hours")).and_then(Value::as_f64);
    let url = settings(user).url;
    let fields = [
        ("kind", string(kind)),
        ("issuer", string(text(sso, "issuer"))),
        ("client", string(text(sso, "client"))),
        ("scopes", string(text(sso, "scopes"))),
        ("groups", string(groups)),
        ("metadata", string(text(saml, "metadata"))),
        ("entity", string(text(saml, "entity"))),
        ("secretFrom", string(whence(home, secret))),
        ("secretName", named(secret)),
        ("roles", roles(sso)),
        ("everyone", string(text(sso, "everyone"))),
        ("hours", hours.map_or(Value::Null, Value::Number)),
        ("url", url.as_deref().map_or(Value::Null, string)),
        ("places", places(url.as_deref())),
        ("directory", directory(home, user)),
    ];
    let fields = fields
        .into_iter()
        .map(|(name, value)| (name.to_string(), value));
    Value::Object(fields.collect())
}

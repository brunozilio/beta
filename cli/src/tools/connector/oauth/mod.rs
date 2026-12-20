mod machine;

pub use machine::{Credentials, Enterprise, Machine, issued};

use super::mcp::{Challenge, challenged};
use json::Value;
use providers::support::oauth::query;
use sdk::ports::Http;

const RESOURCE: &str = "/.well-known/oauth-protected-resource";
const SERVERS: [&str; 2] = [
    "/.well-known/oauth-authorization-server",
    "/.well-known/openid-configuration",
];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Server {
    pub issuer: String,
    pub authorize: String,
    pub token: String,
    pub register: String,
    pub scopes: Vec<String>,
    pub names_itself: bool,
}

fn accept() -> Vec<(String, String)> {
    vec![("Accept".to_string(), "application/json".to_string())]
}

fn fetched(http: &dyn Http, url: &str) -> Option<Value> {
    let reply = http.get(url, &accept()).ok()?;
    let found = (reply.status == 200).then(|| json::parse(&reply.body).ok());
    found.flatten().filter(|value| value.as_object().is_some())
}

fn text(value: &Value, key: &str) -> String {
    let found = value.get(key).and_then(Value::as_str);
    found.unwrap_or("").to_string()
}

fn texts(value: &Value, key: &str) -> Vec<String> {
    let listed = value.get(key).and_then(Value::as_array).unwrap_or_default();
    let strings = listed.iter().filter_map(Value::as_str);
    strings.map(str::to_string).collect()
}

pub fn parts(url: &str) -> (&str, &str) {
    let after = url.find("://").map_or(0, |at| at + 3);
    let slash = url[after..].find('/').map_or(url.len(), |at| at + after);
    (&url[..slash], url[slash..].trim_end_matches('/'))
}

pub fn safe(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match authority.strip_prefix("[::1]") {
        Some(port) => (port.is_empty() || port.starts_with(':')).then_some("[::1]"),
        None => authority.split(':').next(),
    };
    matches!(host, Some("localhost" | "127.0.0.1" | "[::1]"))
}

pub fn same_origin(one: &str, other: &str) -> bool {
    parts(one).0.eq_ignore_ascii_case(parts(other).0)
}

fn same_issuer(found: &Value, issuer: &str) -> bool {
    let named = text(found, "issuer");
    named.is_empty() || named.trim_end_matches('/') == issuer
}

pub fn described(http: &dyn Http, issuer: &str) -> Option<Value> {
    let (origin, path) = parts(issuer);
    let inserted = SERVERS.iter().map(|known| format!("{origin}{known}{path}"));
    let appended = SERVERS.iter().map(|known| format!("{issuer}{known}"));
    let appended = appended.filter(|_| !path.is_empty());
    let mut all = inserted.chain(appended);
    all.find_map(|url| fetched(http, &url).filter(|found| same_issuer(found, issuer)))
}

fn protected(http: &dyn Http, url: &str, challenge: Option<&Challenge>) -> Option<Value> {
    let (origin, path) = parts(url);
    let pointed = challenge.map(|found| found.resource_metadata.clone());
    let pointed = pointed.filter(|at| at.starts_with("https://") || at.starts_with(origin));
    let known = [
        format!("{origin}{RESOURCE}{path}"),
        format!("{origin}{RESOURCE}"),
    ];
    let mut all = pointed.into_iter().chain(known);
    all.find_map(|at| fetched(http, &at))
}

pub fn discovered(http: &dyn Http, url: &str) -> Option<Server> {
    let challenge = challenged(http, url);
    let resource = protected(http, url, challenge.as_ref());
    let (origin, _) = parts(url);
    let issuer = resource
        .as_ref()
        .and_then(|found| texts(found, "authorization_servers").into_iter().next())
        .unwrap_or_else(|| origin.to_string());
    let issuer = issuer.trim_end_matches('/').to_string();
    let described = described(http, &issuer)?;
    let asked = challenge.map(|found| found.scope).unwrap_or_default();
    let scopes = match asked.is_empty() {
        true => resource.map_or(Vec::new(), |found| texts(&found, "scopes_supported")),
        false => asked,
    };
    Some(Server {
        authorize: text(&described, "authorization_endpoint"),
        token: text(&described, "token_endpoint"),
        register: text(&described, "registration_endpoint"),
        issuer: match text(&described, "issuer") {
            empty if empty.is_empty() => issuer,
            named => named,
        },
        scopes,
        names_itself: described.get("authorization_response_iss_parameter_supported")
            == Some(&Value::Bool(true)),
    })
}

pub fn answered_by(server: &Server, answer: &str) -> Result<(), String> {
    let pairs = query(answer);
    let said = pairs.iter().find(|(key, _)| key == "iss");
    match (said, server.names_itself) {
        (Some((_, issuer)), _) if *issuer == server.issuer => Ok(()),
        (Some(_), _) => Err(
            "the sign-in answer came from another authorization server than the one asked, so it was dropped; start the sign-in again".to_string(),
        ),
        (None, true) => Err(
            "the sign-in answer did not name the server that sent it, as that server promises to, so it was dropped; start the sign-in again".to_string(),
        ),
        (None, false) => Ok(()),
    }
}

#[cfg(test)]
mod tests;

use crate::site::object;
use encoding::base64::{decode, encode_url};
use json::Value;

const MADE: &str = "made.";
const NAME: usize = 80;
const LONGEST: usize = 2_048;
const REDIRECTS: usize = 10;
const LOCAL: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];
const RUNS: [&str; 8] = [
    "http",
    "javascript",
    "data",
    "vbscript",
    "file",
    "blob",
    "about",
    "view-source",
];

pub trait Documents: Send + Sync {
    fn read(&self, url: &str) -> Result<String, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub redirects: Vec<String>,
}

pub fn here(url: &str) -> bool {
    local(url).is_some()
}

fn local(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let name = LOCAL.into_iter().find(|name| {
        host.strip_prefix(name).is_some_and(|after| {
            let port = after.strip_prefix(':').unwrap_or("0");
            (after.is_empty() || after.starts_with(':')) && port.parse::<u16>().is_ok()
        })
    })?;
    Some((name, path))
}

pub fn safe(url: &str) -> bool {
    let plain = url.len() <= LONGEST && !url.contains(['#', '\\', '"', '<', '>']);
    if !plain || url.chars().any(|each| each.is_control() || each == ' ') {
        return false;
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let named = scheme.starts_with(|first: char| first.is_ascii_lowercase())
        && scheme.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"+.-".contains(&byte)
        });
    match scheme {
        "https" => {
            let host = rest
                .strip_prefix("//")
                .and_then(|rest| rest.split('/').next());
            host.is_some_and(|host| !host.is_empty() && !host.contains('@'))
        }
        "http" => local(url).is_some(),
        other => named && !RUNS.contains(&other) && !rest.is_empty(),
    }
}

fn read(id: &str, told: &Value) -> Result<Client, String> {
    let listed = told.get("redirect_uris").and_then(Value::as_array);
    let listed = listed.unwrap_or_default().iter();
    let redirects: Vec<String> = listed
        .filter_map(|each| each.as_str().filter(|url| safe(url)))
        .map(str::to_string)
        .collect();
    if redirects.is_empty() || redirects.len() > REDIRECTS {
        return Err("send 1 to 10 redirect_uris, https or on this computer".to_string());
    }
    let name = told
        .get("client_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    let shown = name.chars().filter(|each| !each.is_control());
    let name: String = shown.take(NAME).collect();
    Ok(Client {
        id: id.to_string(),
        name: name.trim().to_string(),
        redirects,
    })
}

pub fn registered(told: &Value) -> Result<Client, String> {
    let client = read("", told)?;
    let redirects = client.redirects.iter().cloned().map(Value::String);
    let kept = object(vec![
        ("client_name", Value::String(client.name.clone())),
        ("redirect_uris", Value::Array(redirects.collect())),
    ]);
    let id = format!("{MADE}{}", encode_url(kept.to_json().as_bytes()));
    match id.len() <= LONGEST {
        true => Ok(Client { id, ..client }),
        false => Err("those redirect_uris are too long".to_string()),
    }
}

pub fn found(documents: Option<&dyn Documents>, id: &str) -> Result<Client, String> {
    if id.len() > LONGEST {
        return Err("that client_id is too long".to_string());
    }
    if let Some(kept) = id.strip_prefix(MADE) {
        let bytes = decode(kept).map_err(|_| "that client_id is not valid".to_string())?;
        return read(id, &json::parse(&String::from_utf8_lossy(&bytes))?);
    }
    let path = id
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'));
    if !safe(id) || path.is_none_or(|(_, path)| path.is_empty()) {
        return Err("that client_id is not valid; register first".to_string());
    }
    let documents = documents.ok_or("this server cannot read client documents")?;
    let told = json::parse(&documents.read(id)?)?;
    match told.get("client_id").and_then(Value::as_str) == Some(id) {
        true => read(id, &told),
        false => Err("the client's document names another client_id".to_string()),
    }
}

impl Client {
    pub fn takes(&self, redirect: &str) -> bool {
        let same = |kept: &String| match (local(kept), local(redirect)) {
            (Some(kept), Some(given)) => kept == given,
            _ => kept == redirect,
        };
        safe(redirect) && self.redirects.iter().any(same)
    }

    pub fn shown(&self, redirect: &str) -> String {
        match self.name.is_empty() {
            true => place(redirect),
            false => self.name.clone(),
        }
    }
}

pub fn place(redirect: &str) -> String {
    let rest = redirect
        .split_once("://")
        .map_or(redirect, |(_, rest)| rest);
    let host = rest.split(['/', '?']).next().unwrap_or(rest);
    match redirect.starts_with("http") {
        true => host.to_string(),
        false => redirect.split(':').next().unwrap_or("").to_string(),
    }
}

#[cfg(test)]
mod tests;

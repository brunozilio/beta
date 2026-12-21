use crate::machine::Programs;
use crate::value::{cut, list, text, whole};
use json::Value;
use std::path::Path;

const ENVIRONMENTS: usize = 20;
const LONGEST: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub struct Deployment {
    pub environment: String,
    pub id: i64,
    pub state: &'static str,
    pub link: String,
}

#[derive(Debug, PartialEq)]
pub enum Look {
    Unread,
    Never,
    Found(Vec<Deployment>),
}

fn named(part: &str) -> bool {
    let allowed = |each: char| each.is_ascii_alphanumeric() || "._-".contains(each);
    !part.is_empty() && part.len() <= 100 && !part.starts_with('.') && part.chars().all(allowed)
}

pub fn repository(url: &str) -> Option<(String, String)> {
    let mut parts = url.strip_prefix("https://")?.split('/');
    let (host, owner, name) = (parts.next()?, parts.next()?, parts.next()?);
    let fine = parts.next() == Some("pull") && [host, owner, name].into_iter().all(named);
    fine.then(|| (host.to_lowercase(), format!("{owner}/{name}")))
}

pub fn web(url: &str) -> bool {
    let schemed = url.starts_with("https://") || url.starts_with("http://");
    let odd = |each: char| each.is_whitespace() || each.is_control() || "\"<>\\`".contains(each);
    schemed && url.len() <= LONGEST && !url.chars().any(odd)
}

pub fn settled(state: &str) -> &'static str {
    match state {
        "success" => "deployed",
        "failure" | "error" => "failed",
        "inactive" => "gone",
        _ => "pending",
    }
}

fn link(status: &Value, state: &str, fallback: &str) -> String {
    let order = match state {
        "deployed" => ["environment_url", "log_url", "target_url"],
        _ => ["log_url", "target_url", "environment_url"],
    };
    let found = order
        .into_iter()
        .map(|name| text(status, name))
        .find(|url| web(url));
    found.unwrap_or(fallback).to_string()
}

pub fn latest(found: &[Value]) -> Vec<(String, i64)> {
    let mut kept: Vec<(String, i64)> = Vec::new();
    for each in found {
        let environment = cut(text(each, "environment").trim(), 100);
        let Some(id) = whole(each, "id").filter(|_| !environment.is_empty()) else {
            continue;
        };
        let room = kept.len() < ENVIRONMENTS;
        match kept.iter_mut().find(|(name, _)| *name == environment) {
            Some(known) => known.1 = known.1.max(id),
            None if room => kept.push((environment, id)),
            None => {}
        }
    }
    kept
}

fn api(programs: &Programs, host: &str, path: &str) -> Option<Value> {
    let mut asked = vec!["gh", "api"];
    if host != "github.com" {
        asked.extend(["--hostname", host]);
    }
    asked.push(path);
    let ran = programs.run(&asked, Path::new("/"));
    json::parse(&ran.out).ok().filter(|_| ran.ok)
}

fn array(found: Option<Value>) -> Option<Vec<Value>> {
    match found? {
        Value::Array(all) => Some(all),
        _ => None,
    }
}

fn kept(known: &[Value], environment: &str, id: i64) -> Option<Deployment> {
    let found = known
        .iter()
        .find(|each| whole(each, "deployment") == Some(id) && text(each, "state") != "pending")?;
    Some(Deployment {
        environment: environment.to_string(),
        id,
        state: settled_name(text(found, "state")),
        link: text(found, "link").to_string(),
    })
}

fn settled_name(state: &str) -> &'static str {
    match state {
        "deployed" => "deployed",
        "failed" => "failed",
        "gone" => "gone",
        _ => "pending",
    }
}

pub fn look(programs: &Programs, target: &Value) -> Look {
    let (host, slug, sha) = (
        text(target, "host"),
        text(target, "repo"),
        text(target, "sha"),
    );
    let asked = format!("repos/{slug}/deployments?sha={sha}&per_page=100");
    let Some(found) = array(api(programs, host, &asked)) else {
        return Look::Unread;
    };
    if found.is_empty() {
        let any = format!("repos/{slug}/deployments?per_page=1");
        return match array(api(programs, host, &any)) {
            Some(any) if any.is_empty() => Look::Never,
            Some(_) => Look::Found(Vec::new()),
            None => Look::Unread,
        };
    }
    let fallback = format!("https://{host}/{slug}/deployments");
    let known = list(target, "seen");
    let read = |(environment, id): (String, i64)| {
        if let Some(known) = kept(known, &environment, id) {
            return known;
        }
        let asked = format!("repos/{slug}/deployments/{id}/statuses?per_page=1");
        let status = array(api(programs, host, &asked)).and_then(|all| all.into_iter().next());
        let status = status.unwrap_or(Value::Null);
        let state = settled(text(&status, "state"));
        let link = link(&status, state, &fallback);
        Deployment {
            environment,
            id,
            state,
            link,
        }
    };
    Look::Found(latest(&found).into_iter().map(read).collect())
}

#[cfg(test)]
mod tests;

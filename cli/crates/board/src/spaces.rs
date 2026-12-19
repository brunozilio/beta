use crate::git::by_name;
use crate::jira::basic;
use crate::settings::{Jira, Settings, Zephyr};
use crate::value::{list, object, said, string, text};
use crate::web::{host, origin};
use json::Value;
use sdk::ports::Http;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const LIFE: Duration = Duration::from_secs(300);
const GATEWAY: &str = "https://api.atlassian.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    pub key: String,
    pub name: String,
}

pub struct Spaces {
    http: Arc<dyn Http>,
    cached: Mutex<Option<(Instant, Value)>>,
}

fn named(each: &Value) -> Space {
    let key = said(each.get("key"));
    let name = match said(each.get("name")) {
        name if name.is_empty() => key.clone(),
        name => name,
    };
    Space { key, name }
}

fn sorted(spaces: Vec<Space>) -> Vec<Space> {
    let mut kept: Vec<Space> = Vec::new();
    for space in spaces {
        if !space.key.is_empty() && !kept.iter().any(|each| each.key == space.key) {
            kept.push(space);
        }
    }
    kept.sort_by(|a, b| by_name(&a.name, &b.name));
    kept
}

pub fn confluence_base(jira: &Jira) -> String {
    if let Some(wiki) = &jira.wiki {
        return wiki.clone();
    }
    let gateway = jira.url.strip_prefix(GATEWAY);
    let site = gateway.and_then(|rest| rest.strip_prefix("/ex/jira/"));
    let site = site.and_then(|rest| rest.split('/').next());
    match site.filter(|site| !site.is_empty()) {
        Some(site) => format!("{GATEWAY}/ex/confluence/{site}"),
        None => origin(&jira.url),
    }
}

fn shown(spaces: Option<&Vec<Space>>) -> Value {
    let each = |space: &Space| {
        object(vec![
            ("key", string(&space.key)),
            ("name", string(&space.name)),
        ])
    };
    spaces.map_or(Value::Null, |all| {
        Value::Array(all.iter().map(each).collect())
    })
}

impl Spaces {
    pub fn new(http: Arc<dyn Http>) -> Spaces {
        Spaces {
            http,
            cached: Mutex::new(None),
        }
    }

    fn fetched(&self, url: &str, authorization: &str) -> Result<Value, String> {
        let header = |name: &str, value: &str| (name.to_string(), value.to_string());
        let headers = [
            header("Authorization", authorization),
            header("Accept", "application/json"),
        ];
        let reply = self.http.get(url, &headers)?;
        match (200..300).contains(&reply.status) {
            true => json::parse(&reply.body),
            false => Err(format!("{} answered {}", host(url), reply.status)),
        }
    }

    fn jira(&self, jira: &Jira) -> Result<Vec<Space>, String> {
        let mut found = Vec::new();
        for start in (0..1000).step_by(100) {
            let url = format!(
                "{}/rest/api/3/project/search?maxResults=100&startAt={start}&orderBy=name",
                jira.url
            );
            let page = self.fetched(&url, &basic(jira))?;
            let values = list(&page, "values");
            found.extend(values.iter().map(named));
            let more = page.get("isLast") == Some(&Value::Bool(false));
            if !more || values.is_empty() {
                break;
            }
        }
        Ok(sorted(found))
    }

    fn confluence(&self, jira: &Jira) -> Result<Vec<Space>, String> {
        let base = confluence_base(jira);
        let mut found = Vec::new();
        let mut next = Some(format!("{base}/wiki/api/v2/spaces?limit=250&type=global"));
        for _ in 0..8 {
            let Some(url) = next.take() else {
                break;
            };
            let page = self.fetched(&url, &basic(jira))?;
            found.extend(list(&page, "results").iter().map(named));
            let link = page.get("_links").map_or("", |links| text(links, "next"));
            let lead = if link.starts_with("/wiki") {
                ""
            } else {
                "/wiki"
            };
            next = (!link.is_empty()).then(|| format!("{base}{lead}{link}"));
        }
        Ok(sorted(found))
    }

    fn zephyr(&self, zephyr: &Zephyr, known: &[Space]) -> Result<Vec<Space>, String> {
        let url = format!("{}/projects?maxResults=1000", zephyr.url);
        let page = self.fetched(&url, &format!("Bearer {}", zephyr.token))?;
        let open = |each: &&Value| each.get("enabled") != Some(&Value::Bool(false));
        let each = |each: &Value| {
            let key = said(each.get("key"));
            let known = known.iter().find(|space| space.key == key);
            let name = known.map_or_else(|| key.clone(), |space| space.name.clone());
            Space { key, name }
        };
        let values = list(&page, "values").iter().filter(open);
        Ok(sorted(values.map(each).collect()))
    }

    pub fn all(&self, settings: &Settings, fresh: bool) -> Value {
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        let young = cached.as_ref().filter(|(at, _)| at.elapsed() < LIFE);
        if let Some((_, found)) = young.filter(|_| !fresh) {
            return found.clone();
        }
        let found = self.asked(settings);
        *cached = Some((Instant::now(), found.clone()));
        found
    }

    fn asked(&self, settings: &Settings) -> Value {
        let jira = settings.jira.as_ref();
        let (projects, wiki) = thread::scope(|scope| {
            let projects = scope.spawn(|| jira.map(|jira| self.jira(jira)));
            let wiki = jira.map(|jira| self.confluence(jira));
            (projects.join().unwrap_or(None), wiki)
        });
        let mut problems = Vec::new();
        let mut taken = |what: &str, found: Option<Result<Vec<Space>, String>>| match found? {
            Ok(spaces) => Some(spaces),
            Err(why) => {
                problems.push(string(format!("{what}: {why}")));
                None
            }
        };
        let projects = taken("Jira", projects);
        let wiki = taken("Confluence", wiki);
        let known = projects.as_deref().unwrap_or_default();
        let tests = settings.zephyr.as_ref();
        let tests = taken("Zephyr", tests.map(|zephyr| self.zephyr(zephyr, known)));
        object(vec![
            ("jira", shown(projects.as_ref())),
            ("confluence", shown(wiki.as_ref())),
            ("zephyr", shown(tests.as_ref())),
            ("problems", Value::Array(problems)),
        ])
    }
}

#[cfg(test)]
mod tests;

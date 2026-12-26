use super::{Service, field};
use json::Value;

const BROWSER: &str = "browser";
const MCP: &str = "mcp";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Granted {
    name: String,
    url: String,
    servers: Vec<String>,
    changes: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grants {
    needed: bool,
    all: Vec<Granted>,
}

fn plain(url: &str) -> &str {
    url.trim().trim_end_matches('/')
}

fn kind(entry: &Value) -> &str {
    match field(entry, "kind") {
        "" => "rest",
        kind => kind,
    }
}

fn granted(value: &Value) -> Granted {
    let servers = value.get("servers").and_then(Value::as_array);
    let servers = servers.unwrap_or_default().iter().filter_map(Value::as_str);
    Granted {
        name: field(value, "name").to_string(),
        url: plain(field(value, "url")).to_string(),
        servers: servers.map(|url| plain(url).to_string()).collect(),
        changes: value.get("changes") == Some(&Value::Bool(true)),
    }
}

impl Granted {
    fn covers(&self, kind: &str, url: &str) -> bool {
        let url = plain(url);
        match kind {
            MCP if self.url.is_empty() => self.servers.iter().any(|each| each == url),
            MCP => self.url == url,
            BROWSER => self.url.is_empty() && self.changes,
            _ => self.url.is_empty(),
        }
    }
}

fn unapproved(name: &str) -> String {
    format!(
        "{name} waits for an administrator to approve it; ask for it in Accounts on the web page"
    )
}

pub fn same(one: &Value, other: &Value) -> bool {
    kind(one) == kind(other) && plain(field(one, "url")) == plain(field(other, "url"))
}

impl Grants {
    pub fn needed(given: Option<&Value>) -> Grants {
        let all = given.and_then(Value::as_array).unwrap_or_default();
        Grants {
            needed: true,
            all: all.iter().map(granted).collect(),
        }
    }

    fn of(&self, name: &str) -> Option<&Granted> {
        self.all.iter().find(|each| each.name == name)
    }

    pub fn named(&self, name: &str) -> Result<(), String> {
        match !self.needed || self.of(name).is_some() {
            true => Ok(()),
            false => Err(unapproved(name)),
        }
    }

    pub fn fits(&self, entry: &Value, before: Option<&Value>) -> Result<(), String> {
        let name = field(entry, "name");
        let covered = self
            .of(name)
            .is_some_and(|each| each.covers(kind(entry), field(entry, "url")));
        let kept = before.is_some_and(|before| same(before, entry));
        match !self.needed || covered || kept {
            true => Ok(()),
            false => Err(unapproved(name)),
        }
    }

    pub fn only_reads(&self, service: &Service) -> bool {
        let kind = service.kind.label().to_lowercase();
        let writes = |each: &Granted| each.changes && each.covers(&kind, &service.url);
        self.needed && self.of(&service.name).is_some_and(|each| !writes(each))
    }
}

#[cfg(test)]
mod tests;

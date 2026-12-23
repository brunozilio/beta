use crate::card::Card;
use crate::machine::now;
use crate::people::Person;
use crate::settings::Jira;
use crate::value::{cut, figure, list, object, said, string, text};
use crate::web::{encoded, origin};
use encoding::base64::encode;
use json::Value;
use sdk::ports::{Http, Reply};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const FIELDS: &str = "summary,description,issuetype,status,updated,assignee,priority";
pub const NAME: &str = "Jira";
pub const MARK: &str = "M11.571 11.513H0a5.218 5.218 0 0 0 5.232 5.215h2.13v2.057A5.215 5.215 0 0 0 12.575 24V12.518a1.005 1.005 0 0 0-1.005-1.005zm5.723-5.756H5.736a5.215 5.215 0 0 0 5.215 5.214h2.129v2.058a5.218 5.218 0 0 0 5.215 5.214V6.758a1.001 1.001 0 0 0-1.001-1.001zM23.013 0H11.455a5.215 5.215 0 0 0 5.215 5.215h2.129v2.057A5.215 5.215 0 0 0 24 12.483V1.005A1.005 1.005 0 0 0 23.013 0Z";
const GATEWAY: &str = "api.atlassian.com";

#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub key: String,
    pub title: String,
    pub description: String,
    pub link: String,
    pub kind: String,
    pub status: String,
    pub updated: u64,
    pub assignee: Assigned,
    pub priority: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assigned {
    pub account: String,
    pub name: String,
    pub email: String,
}

impl Assigned {
    fn of(raw: Option<&Value>) -> Assigned {
        let field = |name: &str| cut(raw.map_or("", |raw| text(raw, name)).trim(), 200);
        Assigned {
            account: account(raw.unwrap_or(&Value::Null)),
            name: field("displayName"),
            email: field("emailAddress"),
        }
    }
}

pub struct Tracker {
    http: Arc<dyn Http>,
    sites: Mutex<HashMap<String, String>>,
}

pub fn basic(jira: &Jira) -> String {
    let pair = format!("{}:{}", jira.user, jira.token);
    format!("Basic {}", encode(pair.as_bytes()))
}

fn walked(node: &Value) -> String {
    let kind = text(node, "type");
    if kind == "text" {
        return text(node, "text").to_string();
    }
    let inner: String = list(node, "content").iter().map(walked).collect();
    match kind {
        "hardBreak" => "\n".to_string(),
        "paragraph" => format!("{inner}\n\n"),
        "heading" => {
            let level = node.get("attrs").and_then(|attrs| attrs.get("level"));
            let level = level.and_then(Value::as_f64).unwrap_or(2.0);
            format!("{} {inner}\n\n", "#".repeat(level as usize))
        }
        "listItem" => format!("- {}\n", inner.trim()),
        "bulletList" | "orderedList" => format!("{inner}\n"),
        "codeBlock" => format!("```\n{inner}\n```\n\n"),
        _ => inner,
    }
}

pub fn plain(document: Option<&Value>) -> String {
    match document {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(words)) => words.clone(),
        Some(document) => walked(document).trim().to_string(),
    }
}

fn instant(stamp: &str) -> Option<u64> {
    let seconds = toolbox::calendar::instant_seconds(stamp)?;
    let zone = stamp
        .get(19..)?
        .trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let digits: String = zone.chars().filter(char::is_ascii_digit).collect();
    let ahead = match (zone.chars().next(), digits.get(..2), digits.get(2..4)) {
        (Some(sign @ ('+' | '-')), Some(hours), Some(minutes)) => {
            let whole = hours.parse::<i64>().ok()? * 3600 + minutes.parse::<i64>().ok()? * 60;
            if sign == '-' { -whole } else { whole }
        }
        _ => 0,
    };
    u64::try_from((seconds - ahead) * 1000).ok()
}

fn account(raw: &Value) -> String {
    let named = ["accountId", "key", "name"].map(|name| text(raw, name).trim());
    let found = named.into_iter().find(|name| !name.is_empty());
    cut(found.unwrap_or(""), 200)
}

fn browse(key: &str, own: &str, site: &str) -> String {
    let origin = origin(own);
    if !origin.is_empty() && !origin.contains(GATEWAY) {
        return format!("{origin}/browse/{key}");
    }
    match site {
        "" => String::new(),
        site => format!("{site}/browse/{key}"),
    }
}

impl Tracker {
    pub fn new(http: Arc<dyn Http>) -> Tracker {
        Tracker {
            http,
            sites: Mutex::default(),
        }
    }

    fn call(&self, jira: &Jira, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let header = |name: &str, value: &str| (name.to_string(), value.to_string());
        let headers = [
            header("Authorization", &basic(jira)),
            header("Accept", "application/json"),
            header("Content-Type", "application/json"),
        ];
        let url = format!("{}{path}", jira.url);
        let Reply { status, body } = match body {
            Some(body) => self.http.post(&url, &headers, &body.to_json())?,
            None => self.http.get(&url, &headers)?,
        };
        if !(200..300).contains(&status) {
            let words = cut(&body, 300);
            return Err(format!(
                "Jira answered {status} on {path}: {words}; check the jira connector in /tools"
            ));
        }
        match body.trim() {
            "" => Ok(Value::Null),
            body => json::parse(body),
        }
    }

    fn sites(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.sites.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn site(&self, jira: &Jira) -> String {
        if !jira.site.is_empty() {
            return jira.site.clone();
        }
        if let Some(site) = self.sites().get(&jira.url) {
            return site.clone();
        }
        let info = self.call(jira, "/rest/api/2/serverInfo", None);
        let info = info.unwrap_or(Value::Null);
        let url = text(&info, "baseUrl");
        let url = url.strip_suffix('/').unwrap_or(url).to_string();
        if !url.is_empty() {
            self.sites().insert(jira.url.clone(), url.clone());
        }
        url
    }

    fn issue(raw: &Value, site: &str) -> Issue {
        let null = Value::Null;
        let fields = raw.get("fields").unwrap_or(&null);
        let named = |name: &str| {
            let found = fields.get(name).map_or("", |field| text(field, "name"));
            found.to_string()
        };
        let key = text(raw, "key").to_string();
        let title = match text(fields, "summary") {
            "" => key.clone(),
            summary => summary.to_string(),
        };
        Issue {
            title,
            description: plain(fields.get("description")),
            link: browse(&key, text(raw, "self"), site),
            kind: named("issuetype"),
            status: named("status"),
            assignee: Assigned::of(fields.get("assignee")),
            priority: named("priority"),
            updated: instant(text(fields, "updated")).unwrap_or_else(now),
            key,
        }
    }

    pub fn search(&self, jira: &Jira, jql: &str) -> Result<Vec<Issue>, String> {
        let site = self.site(jira);
        let query = format!("jql={}&maxResults=50&fields={FIELDS}", encoded(jql));
        let found = self
            .call(jira, &format!("/rest/api/3/search/jql?{query}"), None)
            .or_else(|_| self.call(jira, &format!("/rest/api/2/search?{query}"), None))?;
        let issues = list(&found, "issues").iter();
        Ok(issues.map(|raw| Tracker::issue(raw, &site)).collect())
    }

    pub fn comment(&self, jira: &Jira, key: &str, words: &str) -> Result<(), String> {
        let path = format!("/rest/api/2/issue/{}/comment", encoded(key));
        let body = object(vec![("body", string(words))]);
        self.call(jira, &path, Some(&body)).map(|_| ())
    }

    pub fn transition(
        &self,
        jira: &Jira,
        key: &str,
        wanted: &[&str],
    ) -> Result<Option<String>, String> {
        let path = format!("/rest/api/2/issue/{}/transitions", encoded(key));
        let listed = self.call(jira, &path, None)?;
        let names: Vec<String> = wanted.iter().map(|name| name.to_lowercase()).collect();
        let reached = |each: &Value| {
            let to = each.get("to").map_or("", |to| text(to, "name"));
            to.to_string()
        };
        let fits = |each: &&Value| {
            names.contains(&text(each, "name").to_lowercase())
                || names.contains(&reached(each).to_lowercase())
        };
        let Some(found) = list(&listed, "transitions").iter().find(fits) else {
            return Ok(None);
        };
        let id = object(vec![("id", string(said(found.get("id"))))]);
        let body = object(vec![("transition", id)]);
        self.call(jira, &path, Some(&body))?;
        Ok(Some(match reached(found) {
            to if to.is_empty() => text(found, "name").to_string(),
            to => to,
        }))
    }

    pub fn account(&self, jira: &Jira) -> Result<String, String> {
        Ok(account(&self.call(jira, "/rest/api/2/myself", None)?))
    }

    pub fn me(&self, jira: &Jira) -> Result<String, String> {
        let found = self.call(jira, "/rest/api/2/myself", None)?;
        let named = ["displayName", "emailAddress"].map(|name| text(&found, name));
        let named = named.into_iter().find(|name| !name.is_empty());
        Ok(named.unwrap_or("connected").to_string())
    }
}

impl Issue {
    pub fn known(&self, card: &Card, (person, own): (&Person, bool)) -> bool {
        let kept = !card.text("account").is_empty();
        let private = own || kept;
        let (there, here) = (origin(card.text("link")), origin(&self.link));
        let told = !there.is_empty() && !here.is_empty();
        let elsewhere = private && told && there != here;
        card.is("key", &self.key) && !elsewhere && (!private || person.sees(card))
    }

    pub fn refresh(&self, card: &mut Card, project: &str) {
        card.say("title", &self.title);
        card.say("description", &self.description);
        card.say("jiraStatus", &self.status);
        if !self.link.is_empty() {
            card.say("link", &self.link);
        }
        if card.text("worktree").is_empty() && card.text("project").is_empty() {
            card.say("project", project);
        }
    }

    pub fn fields(&self, project: &str) -> Vec<(&'static str, Value)> {
        vec![
            ("project", string(project)),
            ("updatedAt", figure(self.updated)),
            ("key", string(&self.key)),
            ("title", string(&self.title)),
            ("description", string(&self.description)),
            ("source", string("jira")),
            ("link", string(&self.link)),
            ("issueType", string(&self.kind)),
            ("jiraStatus", string(&self.status)),
            ("createdAt", figure(self.updated)),
        ]
    }
}

mod standing;

pub use standing::Standing;

#[cfg(test)]
mod tests;

use crate::machine::Programs;
use crate::reviewing::OFF;
use crate::store::write_whole;
use crate::tiers;
use crate::value::{list, object, string, text};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};

pub const JQL: &str = "statusCategory != Done AND (assignee = currentUser() OR assignee is EMPTY) ORDER BY updated DESC";
const KEPT: &str = "settings.json";
const REVIEW: &str = "review_model";
const MODELS: [&str; 7] = [
    "model",
    "large_model",
    "execute_model",
    REVIEW,
    "small_model",
    "plan_small_model",
    "build_small_model",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jira {
    pub url: String,
    pub user: String,
    pub token: String,
    pub wiki: Option<String>,
    pub site: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zephyr {
    pub url: String,
    pub token: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub model: String,
    pub models: Vec<String>,
    pub review: String,
    pub effort: String,
    pub tiers: Value,
    pub jira: Option<Jira>,
    pub zephyr: Option<Zephyr>,
    pub jql: String,
    pub sandboxed: bool,
}

fn read(file: PathBuf) -> Value {
    let text = fs::read_to_string(file).unwrap_or_default();
    json::parse(&text).unwrap_or(Value::Null)
}

fn trimmed(url: &str) -> String {
    url.strip_suffix('/').unwrap_or(url).to_string()
}

fn secret(programs: &Programs, entry: &Value, grants: &Value, what: &str) -> String {
    let name = text(entry, what);
    if name.is_empty() {
        return String::new();
    }
    if let Some(value) = programs.variable(name) {
        return value.to_string();
    }
    let kept = (text(entry, "auth") == "kept").then(|| grants.get(text(entry, "name")));
    let kept = kept.flatten().map_or("", |kept| text(kept, name));
    kept.to_string()
}

fn connector<'a>(settings: &'a Value, name: &str) -> Option<&'a Value> {
    let mut all = list(settings, "connectors").iter();
    all.find(|each| text(each, "name") == name && !text(each, "url").is_empty())
}

pub fn jira_from(programs: &Programs, settings: &Value, grants: &Value) -> Option<Jira> {
    let variable = |name| programs.variable(name).map(str::to_string);
    let given = (
        variable("JIRA_URL"),
        variable("JIRA_USER"),
        variable("JIRA_TOKEN"),
    );
    let site = trimmed(programs.variable("JIRA_SITE").unwrap_or(""));
    if let (Some(url), Some(user), Some(token)) = given {
        return Some(Jira {
            url: trimmed(&url),
            user,
            token,
            wiki: None,
            site,
        });
    }
    let entry = connector(settings, "atlassian").or_else(|| connector(settings, "jira"))?;
    let user = secret(programs, entry, grants, "user");
    let token = secret(programs, entry, grants, "token");
    let wiki = entry
        .get("routes")
        .map_or("", |routes| text(routes, "/wiki"));
    (!user.is_empty() && !token.is_empty()).then(|| Jira {
        url: trimmed(text(entry, "url")),
        user,
        token,
        wiki: (!wiki.is_empty()).then(|| trimmed(wiki)),
        site,
    })
}

pub fn zephyr_from(programs: &Programs, settings: &Value, grants: &Value) -> Option<Zephyr> {
    let given = (
        programs.variable("ZEPHYR_URL"),
        programs.variable("ZEPHYR_TOKEN"),
    );
    if let (Some(url), Some(token)) = given {
        return Some(Zephyr {
            url: trimmed(url),
            token: token.to_string(),
        });
    }
    let entry = connector(settings, "zephyr")?;
    let token = secret(programs, entry, grants, "token");
    (!token.is_empty()).then(|| Zephyr {
        url: trimmed(text(entry, "url")),
        token,
    })
}

fn sandboxed(kept: &Value) -> bool {
    let given = kept.get("sandbox").filter(|given| **given != Value::Null);
    given.is_some_and(|given| given.as_str() != Some("off"))
}

pub fn own_jira(folder: &Path) -> Option<Jira> {
    let (kept, grants) = (
        read(folder.join("config.json")),
        read(folder.join("grants.json")),
    );
    jira_from(&Programs::default(), &kept, &grants).filter(|jira| jira.url.starts_with("https://"))
}

pub fn own_choice(folder: &Path) -> (String, String) {
    let kept = read(folder.join("config.json"));
    let chosen = |name: &str| text(&kept, name).to_string();
    (chosen("model"), chosen("effort"))
}

pub fn own_review(folder: &Path) -> String {
    text(&read(folder.join("config.json")), REVIEW).to_string()
}

pub fn own_tiers(folder: &Path) -> Value {
    tiers::kept(&read(folder.join("config.json")))
}

pub fn load(programs: &Programs, home: &Path, data: &Path) -> Settings {
    let kept = read(home.join("config.json"));
    let grants = read(home.join("grants.json"));
    let mut models: Vec<String> = Vec::new();
    for name in MODELS {
        let model = text(&kept, name).to_string();
        if !model.is_empty() && model != OFF && !models.contains(&model) {
            models.push(model);
        }
    }
    let own = read(data.join(KEPT));
    let jql = programs.variable("BOARD_JQL").unwrap_or(text(&own, "jql"));
    Settings {
        model: text(&kept, "model").to_string(),
        models,
        review: text(&kept, REVIEW).to_string(),
        effort: match text(&kept, "effort") {
            "" => sdk::settings::DEFAULT_EFFORT,
            effort => effort,
        }
        .to_string(),
        tiers: tiers::kept(&kept),
        jira: jira_from(programs, &kept, &grants),
        zephyr: zephyr_from(programs, &kept, &grants),
        jql: if jql.is_empty() { JQL } else { jql }.to_string(),
        sandboxed: sandboxed(&kept),
    }
}

pub fn keep_query(data: &Path, query: &str) -> Result<(), String> {
    let query = match query.trim() {
        "" => JQL,
        query => query,
    };
    let kept = object(vec![("jql", string(query))]);
    write_whole(&data.join(KEPT), &kept.to_json())
}

#[cfg(test)]
mod tests;

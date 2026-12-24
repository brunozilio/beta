use crate::autonomy;
use crate::card::Card;
use crate::git::{Repository, by_name, repositories};
use crate::machine::{Programs, now};
use crate::notes;
use crate::store::write_whole;
use crate::value::{cut, figure, list, object, said, set, string, text, whole};
use json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

const MOST: usize = 30;
const CONTEXT: usize = 20_000;
const LIMIT: i64 = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Project(pub Value);

impl Project {
    pub fn text(&self, name: &str) -> &str {
        text(&self.0, name)
    }

    pub fn folders(&self) -> Vec<&str> {
        let folders = list(&self.0, "folders").iter();
        folders.filter_map(Value::as_str).collect()
    }

    pub fn repositories(&self) -> Vec<Repository> {
        let mut found: Vec<Repository> = Vec::new();
        for folder in self.folders().into_iter().map(Path::new) {
            let here = match folder.join(".git").exists() {
                true => vec![Repository {
                    name: folder.file_name().map_or_else(
                        || folder.to_string_lossy().into_owned(),
                        |name| name.to_string_lossy().into_owned(),
                    ),
                    path: folder.to_string_lossy().into_owned(),
                }],
                false => repositories(folder),
            };
            let fresh = here.into_iter();
            let known = |repo: &Repository| found.iter().any(|each| each.path == repo.path);
            let fresh: Vec<Repository> = fresh.filter(|repo| !known(repo)).collect();
            found.extend(fresh);
        }
        numbered(found)
    }
}

fn numbered(found: Vec<Repository>) -> Vec<Repository> {
    let mut named: Vec<String> = Vec::new();
    let each = |repo: Repository| {
        let seen = named.iter().filter(|name| **name == repo.name).count();
        named.push(repo.name.clone());
        let name = match seen {
            0 => repo.name,
            seen => format!("{}-{}", repo.name, seen + 1),
        };
        Repository { name, ..repo }
    };
    found.into_iter().map(each).collect()
}

fn key(given: Option<&Value>, what: &str) -> Result<String, String> {
    let words = said(given).trim().to_string();
    let mut letters = words.chars();
    let fits = |letter: char| letter.is_ascii_alphanumeric() || "_~-".contains(letter);
    let plain = letters
        .next()
        .is_none_or(|first| first.is_ascii_alphabetic())
        && letters.all(fits)
        && words.len() <= 50;
    if !plain {
        return Err(format!("{what} must be a key like SHOP"));
    }
    match what {
        "the Confluence space" => Ok(words),
        _ => Ok(words.to_uppercase()),
    }
}

fn limit(given: Option<&Value>) -> Result<Value, String> {
    let blank = |value: &&Value| **value != Value::Null && !said(Some(value)).trim().is_empty();
    let Some(given) = given.filter(blank) else {
        return Ok(Value::Null);
    };
    let read = whole(&object(vec![("limit", given.clone())]), "limit");
    match read.filter(|limit| (0..=LIMIT).contains(limit)) {
        Some(0) => Ok(Value::Null),
        Some(limit) => Ok(Value::Number(limit as f64)),
        None => Err("write the month's limit in whole dollars, up to 1,000,000".to_string()),
    }
}

fn autonomy(given: Option<&Value>) -> Result<Value, String> {
    let level = autonomy::level(&said(given));
    let why = "pick what goes on without a person: merge, fix or off";
    level.map(string).ok_or_else(|| why.to_string())
}

fn expanded(programs: &Programs, given: &str) -> PathBuf {
    let given = given.trim();
    let home = programs.variable("HOME");
    match (given.strip_prefix('~'), home) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => {
            PathBuf::from(format!("{home}{rest}"))
        }
        _ => PathBuf::from(given),
    }
}

fn folder(programs: &Programs, given: &str) -> Result<String, String> {
    let asked = expanded(programs, given);
    let shown = asked.to_string_lossy();
    if !asked.is_absolute() {
        let named = if shown.is_empty() {
            "a folder"
        } else {
            &*shown
        };
        return Err(format!("{named} is not an absolute path"));
    }
    let mut plain = PathBuf::new();
    for part in asked.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            part => plain.push(part),
        }
    }
    let path = plain.to_string_lossy().into_owned();
    match plain.is_dir() {
        true => Ok(path),
        false => Err(format!("{path} is not a folder on this computer")),
    }
}

fn folders(programs: &Programs, given: &[Value]) -> Result<Vec<Value>, String> {
    let mut all: Vec<String> = Vec::new();
    for each in given {
        let each = said(Some(each));
        if each.trim().is_empty() {
            continue;
        }
        let path = folder(programs, &each)?;
        if !all.contains(&path) {
            all.push(path);
        }
    }
    if all.is_empty() {
        return Err("add a folder".to_string());
    }
    if all.len() > MOST {
        return Err(format!("a project holds at most {MOST} folders"));
    }
    Ok(all.into_iter().map(Value::String).collect())
}

pub fn checked(
    programs: &Programs,
    body: &Value,
    (id, before): (&str, Option<&Project>),
) -> Result<Project, String> {
    let given = |name: &str| {
        let found = body.get(name).filter(|value| **value != Value::Null);
        found.or_else(|| before.and_then(|project| project.0.get(name)))
    };
    let name = cut(said(given("name")).trim(), 80);
    if name.is_empty() {
        return Err("name the project".to_string());
    }
    let listed = body.get("folders").and_then(Value::as_array);
    let kept = || before.map_or(&[][..], |project| list(&project.0, "folders"));
    let folders = folders(programs, listed.unwrap_or_else(kept))?;
    let context = said(given("context"));
    if context.chars().count() > CONTEXT {
        return Err("keep the project context under 20,000 characters".to_string());
    }
    let at = figure(now());
    let created = before.and_then(|project| project.0.get("createdAt"));
    let created = created.cloned().unwrap_or_else(|| at.clone());
    let fields = vec![
        ("id", string(before.map_or(id, |each| each.text("id")))),
        ("name", string(name)),
        ("folders", Value::Array(folders)),
        ("jira", string(key(given("jira"), "the Jira space")?)),
        (
            "confluence",
            string(key(given("confluence"), "the Confluence space")?),
        ),
        (
            "zephyr",
            string(key(given("zephyr"), "the Zephyr project")?),
        ),
        ("context", string(context)),
        ("limit", limit(given("limit"))?),
        (autonomy::FIELD, autonomy(given(autonomy::FIELD))?),
        ("createdAt", created),
        ("updatedAt", at),
    ];
    let mut whole = before.map_or_else(|| object(Vec::new()), |project| project.0.clone());
    for (name, value) in fields {
        set(&mut whole, name, value);
    }
    notes::taken_out(&mut whole);
    Ok(Project(whole))
}

pub struct Projects {
    file: PathBuf,
    list: Mutex<Vec<Project>>,
}

impl Projects {
    pub fn open(folder: &Path) -> Result<Projects, String> {
        let file = folder.join("projects.json");
        let read = match file.exists() {
            true => fs::read_to_string(&file)
                .map_err(|error| error.to_string())
                .and_then(|text| json::parse(&text)),
            false => Ok(Value::Array(Vec::new())),
        };
        let read = read.map_err(|why| format!("cannot read {}: {why}", file.display()))?;
        let mut all = read.as_array().unwrap_or_default().to_vec();
        let moved = all.iter_mut().map(notes::taken_out);
        let moved = moved.filter(|moved| *moved).count() > 0;
        let projects = Projects {
            list: Mutex::new(all.into_iter().map(Project).collect()),
            file,
        };
        if moved {
            projects.save(&projects.held())?;
        }
        Ok(projects)
    }

    fn held(&self) -> MutexGuard<'_, Vec<Project>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn all(&self) -> Vec<Project> {
        let mut all = self.held().clone();
        all.sort_by(|a, b| by_name(a.text("name"), b.text("name")));
        all
    }

    pub fn get(&self, id: &str) -> Option<Project> {
        let held = self.held();
        held.iter()
            .find(|project| project.text("id") == id)
            .cloned()
    }

    pub fn of(&self, card: &Card) -> Option<Project> {
        self.get(card.text("project"))
    }

    pub fn put(&self, project: Project) -> Result<Project, String> {
        let mut held = self.held();
        let same = |each: &&mut Project| each.text("id") == project.text("id");
        match held.iter_mut().find(same) {
            Some(each) => *each = project.clone(),
            None => held.push(project.clone()),
        }
        self.save(&held)?;
        Ok(project)
    }

    pub fn change(&self, id: &str, work: impl FnOnce(&mut Value) -> bool) -> Result<bool, String> {
        let mut held = self.held();
        let found = held.iter_mut().find(|project| project.text("id") == id);
        let changed = found.is_some_and(|project| work(&mut project.0));
        if changed {
            self.save(&held)?;
        }
        Ok(changed)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut held = self.held();
        held.retain(|project| project.text("id") != id);
        self.save(&held)
    }

    fn save(&self, held: &[Project]) -> Result<(), String> {
        let all = held.iter().map(|project| project.0.clone()).collect();
        write_whole(&self.file, &Value::Array(all).to_indented(2))
    }
}

#[cfg(test)]
mod tests;

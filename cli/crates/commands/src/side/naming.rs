use super::{SMALL, asked, spoken};
use builtin::prompts::{NAMER, PRIORITIZER, SORTER};
use builtin::store::JsonFiles;
use harness::Session;
use json::Value;
use std::path::Path;

const TITLE_CHARS: usize = 60;
const SEEN_CHARS: usize = 1_000;
const TITLE: &str = "title";
const PRIORITY: &str = "priority";
const TYPE: &str = "type";
const KIND: &str = "kind";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Classes {
    pub priority: String,
    pub sort: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct About {
    pub project: String,
    pub repositories: Vec<String>,
    pub taken: Vec<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub person: String,
    pub agent: String,
    pub about: About,
}

impl Asked {
    pub fn read(given: &str) -> Asked {
        let plain = || Asked {
            person: given.to_string(),
            ..Asked::default()
        };
        let Some(value) = json::parse(given).ok() else {
            return plain();
        };
        let line = |name: &str| value.get(name).and_then(Value::as_str);
        let Some(person) = line("person") else {
            return plain();
        };
        let all = |name: &str| {
            let named = value.get(name).and_then(Value::as_array);
            let named = named.into_iter().flatten().filter_map(Value::as_str);
            named.map(str::to_string).collect()
        };
        Asked {
            person: person.to_string(),
            agent: line("agent").unwrap_or_default().to_string(),
            about: About {
                project: line("project").unwrap_or_default().to_string(),
                repositories: all("repositories"),
                taken: all("taken"),
            },
        }
    }

    fn told(&self) -> String {
        let person = format!("person: {}", self.person.trim());
        match self.agent.trim() {
            "" => person,
            agent => format!("{person}\n\nagent: {agent}"),
        }
    }
}

fn plain(text: &str) -> String {
    let closed = text.replace("</session", "< /session");
    closed.replace("</context", "< /context")
}

fn seen(about: &About, session: &str) -> String {
    let session = format!("<session>\n{}\n</session>", plain(session));
    let known = [
        ("project", about.project.clone()),
        ("repositories", about.repositories.join(", ")),
        ("titles already taken", about.taken.join("; ")),
    ];
    let known = known.iter().filter(|(_, names)| !names.trim().is_empty());
    let known: Vec<String> = known
        .map(|(what, names)| format!("{what}: {}", plain(names)))
        .collect();
    match known.is_empty() {
        true => session,
        false => format!("<context>\n{}\n</context>\n{session}", known.join("\n")),
    }
}

fn answered(reply: &str) -> Option<Value> {
    let start = reply.find('{')?;
    let end = reply.rfind('}')?;
    json::parse(reply.get(start..=end)?).ok()
}

fn line(answer: &Value, name: &str) -> Option<String> {
    let line = answer.get(name)?.as_str()?.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

fn read(reply: &str, name: &str) -> Option<String> {
    line(&answered(reply)?, name)
}

fn asking(language: &str) -> String {
    match language {
        "" => NAMER.to_string(),
        language => format!(
            "{NAMER}\n\nWhatever language the session is written in, write the title in {language}."
        ),
    }
}

pub fn named(session: &mut Session, given: &Asked, language: &str) -> Result<String, String> {
    let seen = seen(&given.about, &given.told());
    let reply = asked(session, (TITLE, Some(SMALL)), &asking(language), seen)?;
    read(&reply, TITLE).ok_or_else(|| "the model gave no title".to_string())
}

fn classes(reply: &str) -> Result<Classes, String> {
    let answer = answered(reply).unwrap_or(Value::Null);
    let classes = Classes {
        priority: line(&answer, PRIORITY).unwrap_or_default(),
        sort: line(&answer, TYPE).unwrap_or_default(),
    };
    match classes == Classes::default() {
        true => Err("the model gave no priority and no type".to_string()),
        false => Ok(classes),
    }
}

pub fn ranked(session: &mut Session, given: &Asked) -> Result<Classes, String> {
    let seen = seen(&About::default(), &given.told());
    let reply = asked(session, (PRIORITY, Some(SMALL)), PRIORITIZER, seen)?;
    classes(&reply)
}

pub fn sorted(session: &mut Session, given: &Asked) -> Result<String, String> {
    let seen = seen(&given.about, &given.told());
    let reply = asked(session, (KIND, Some(SMALL)), SORTER, seen)?;
    read(&reply, KIND).ok_or_else(|| "the model gave no kind".to_string())
}

fn within(root: &str) -> About {
    let folder = Path::new(root).file_name();
    About {
        project: folder.map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        ..About::default()
    }
}

pub fn name(session: &mut Session, kept: &JsonFiles, root: &str) -> Result<String, String> {
    if session.messages().is_empty() {
        return Err("there is nothing to name yet; send a message first".to_string());
    }
    let seen = seen(&within(root), &spoken(session.messages(), SEEN_CHARS));
    let reply = asked(session, (TITLE, Some(SMALL)), NAMER, seen)?;
    let title = read(&reply, TITLE)
        .ok_or_else(|| "the model gave no title; try /rename again".to_string())?;
    let title: String = title.chars().take(TITLE_CHARS).collect();
    kept.set_title(session.id(), &title)
}

#[cfg(test)]
mod tests;

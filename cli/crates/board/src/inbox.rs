use crate::store::write_whole;
use crate::value::{figure, object};
use json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

const FILE: &str = "inbox.json";
const DAY: u64 = 24 * 60 * 60 * 1000;
pub const KEPT: u64 = 30 * DAY;
pub const FURTHEST: u64 = 30 * DAY;
const MOST: usize = 500;
const LONGEST: usize = 120;

static HELD: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub read: Vec<(String, u64)>,
    pub snoozed: Vec<(String, u64)>,
}

pub fn key(given: Option<&Value>) -> Result<String, String> {
    let why = "name the item with its key: up to 120 letters, digits, '-', '_', '.' or ':'";
    let given = given.and_then(Value::as_str).unwrap_or_default();
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte);
    let valid = !given.is_empty() && given.len() <= LONGEST && given.bytes().all(fits);
    valid
        .then(|| given.to_string())
        .ok_or_else(|| why.to_string())
}

pub fn until(given: Option<&Value>, now: u64) -> Result<Option<u64>, String> {
    let at = match given {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(at)) if at.fract() == 0.0 && *at >= 0.0 => *at as u64,
        Some(_) => return Err("send until as a time in milliseconds, or null to wake it".into()),
    };
    match at {
        0 => Ok(None),
        at if at > now && at <= now + FURTHEST => Ok(Some(at)),
        _ => Err("snooze it until a time ahead, at most 30 days from now".to_string()),
    }
}

fn pairs(value: Option<&Value>) -> Vec<(String, u64)> {
    let fields = value.and_then(Value::as_object).unwrap_or_default();
    let each = |(name, at): &(String, Value)| {
        let at = at.as_f64().filter(|at| *at >= 0.0)?;
        key(Some(&Value::String(name.clone()))).ok()?;
        Some((name.clone(), at as u64))
    };
    fields.iter().filter_map(each).collect()
}

fn listed(pairs: &[(String, u64)]) -> Value {
    let each = |(name, at): &(String, u64)| (name.clone(), figure(*at));
    Value::Object(pairs.iter().map(each).collect())
}

impl Marks {
    pub fn read_from(value: Option<&Value>) -> Marks {
        Marks {
            read: pairs(value.and_then(|value| value.get("read"))),
            snoozed: pairs(value.and_then(|value| value.get("snoozed"))),
        }
    }

    pub fn value(&self) -> Value {
        object(vec![
            ("read", listed(&self.read)),
            ("snoozed", listed(&self.snoozed)),
        ])
    }

    pub fn pruned(mut self, now: u64) -> Marks {
        self.read.retain(|(_, at)| at.saturating_add(KEPT) > now);
        self.snoozed.retain(|(_, until)| *until > now);
        for kept in [&mut self.read, &mut self.snoozed] {
            kept.sort_by_key(|one| std::cmp::Reverse(one.1));
            kept.truncate(MOST);
        }
        self
    }

    pub fn mark(&mut self, keys: &[String], now: u64) {
        self.read.retain(|(name, _)| !keys.contains(name));
        self.read
            .extend(keys.iter().map(|name| (name.clone(), now)));
    }

    pub fn snooze(&mut self, name: &str, until: Option<u64>) {
        self.snoozed.retain(|(each, _)| each != name);
        if let Some(until) = until {
            self.read.retain(|(each, _)| each != name);
            self.snoozed.push((name.to_string(), until));
        }
    }
}

fn load(file: &Path) -> Result<Value, String> {
    let unread = |why: String| format!("cannot read {}: {why}; fix or remove it", file.display());
    match fs::read_to_string(file) {
        Ok(read) => match json::parse(&read).map_err(unread)? {
            all @ Value::Object(_) => Ok(all),
            _ => Err(unread("it is not an object".to_string())),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Value::Object(Vec::new())),
        Err(error) => Err(unread(error.to_string())),
    }
}

pub fn of(data: &Path, person: &str, now: u64) -> Result<Marks, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let all = load(&data.join(FILE))?;
    Ok(Marks::read_from(all.get(person)).pruned(now))
}

pub fn change(
    data: &Path,
    (person, now): (&str, u64),
    work: impl FnOnce(&mut Marks),
) -> Result<Marks, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let file = data.join(FILE);
    let mut all = load(&file)?;
    let mut marks = Marks::read_from(all.get(person)).pruned(now);
    work(&mut marks);
    let marks = marks.pruned(now);
    if let Value::Object(people) = &mut all {
        people.retain(|(each, _)| each != person);
        people.push((person.to_string(), marks.value()));
    }
    write_whole(&file, &all.to_json())?;
    Ok(marks)
}

#[cfg(test)]
mod tests;

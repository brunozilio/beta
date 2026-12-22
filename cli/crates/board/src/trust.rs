use crate::lasting::action;
use crate::people::Person;
use crate::store::write_whole;
use crate::value::{figure, list, object, string, text, whole};
use access::Role;
use json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

const FILE: &str = "rules.json";
const DAY: u64 = 24 * 60 * 60 * 1000;
pub const WINDOW: u64 = 30 * DAY;
pub const ENOUGH: usize = 5;
pub const MOST: usize = 50;
const TALLIES: usize = 200;
const TIMES: usize = 50;
const BYTES: u64 = 4 * 1024 * 1024;
const NAMED: usize = 200;
pub const TOO_FEW: &str = "accept it a few more times before making a rule of it";
pub const FULL: &str = "a squad holds at most 50 rules; remove one first";

static HELD: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maker {
    pub id: String,
    pub name: String,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub scope: String,
    pub by: Maker,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tally {
    pub scope: String,
    pub by: Maker,
    pub times: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Kept {
    rules: Vec<Rule>,
    tallies: Vec<Tally>,
}

impl From<&Person> for Maker {
    fn from(person: &Person) -> Maker {
        Maker {
            id: person.id.clone(),
            name: person.name.clone(),
            role: person.role,
        }
    }
}

impl Maker {
    fn read(value: &Value) -> Option<Maker> {
        let by = value.get("by")?;
        let (id, name) = (text(by, "id"), text(by, "name"));
        let fits = !id.is_empty() && id.len() <= NAMED && name.chars().count() <= NAMED;
        let role = Role::named(text(by, "role")).filter(|role| *role >= Role::Operator)?;
        fits.then(|| Maker {
            id: id.to_string(),
            name: name.to_string(),
            role,
        })
    }

    fn value(&self) -> Value {
        object(vec![
            ("id", string(&self.id)),
            ("name", string(&self.name)),
            ("role", string(self.role.name())),
        ])
    }
}

fn scoped(value: &Value) -> Option<String> {
    let scope = text(value, "scope");
    action(scope).map(|_| scope.to_string())
}

impl Rule {
    fn read(value: &Value) -> Option<Rule> {
        Some(Rule {
            id: Some(text(value, "id")).filter(|id| !id.is_empty())?.into(),
            scope: scoped(value)?,
            by: Maker::read(value)?,
            at: u64::try_from(whole(value, "at")?).ok()?,
        })
    }

    fn value(&self) -> Value {
        object(vec![
            ("id", string(&self.id)),
            ("scope", string(&self.scope)),
            ("by", self.by.value()),
            ("at", figure(self.at)),
        ])
    }
}

impl Tally {
    fn read(value: &Value) -> Option<Tally> {
        let times = list(value, "times").iter().filter_map(Value::as_f64);
        Some(Tally {
            scope: scoped(value)?,
            by: Maker::read(value)?,
            times: times.filter(|at| *at >= 0.0).map(|at| at as u64).collect(),
        })
    }

    fn value(&self) -> Value {
        let times = self.times.iter().map(|at| figure(*at)).collect();
        object(vec![
            ("scope", string(&self.scope)),
            ("by", self.by.value()),
            ("times", Value::Array(times)),
        ])
    }

    fn within(&mut self, now: u64) -> bool {
        self.times
            .retain(|at| *at <= now && at.saturating_add(WINDOW) > now);
        let over = self.times.len().saturating_sub(TIMES);
        self.times.drain(..over);
        !self.times.is_empty()
    }
}

impl Kept {
    fn read(value: &Value) -> Kept {
        let rules = list(value, "rules").iter().filter_map(Rule::read);
        let tallies = list(value, "accepted").iter().filter_map(Tally::read);
        Kept {
            rules: rules.take(MOST).collect(),
            tallies: tallies.take(TALLIES).collect(),
        }
    }

    fn value(&self) -> Value {
        let rules = self.rules.iter().map(Rule::value).collect();
        let tallies = self.tallies.iter().map(Tally::value).collect();
        object(vec![
            ("rules", Value::Array(rules)),
            ("accepted", Value::Array(tallies)),
        ])
    }

    fn recent(mut self, now: u64) -> Kept {
        self.tallies.retain_mut(|tally| tally.within(now));
        self
    }

    fn counted(&mut self, by: &Person, scope: &str, now: u64) {
        let same = |tally: &Tally| tally.scope == scope && tally.by.id == by.id;
        let found = self.tallies.iter().position(same);
        let mut tally = match found {
            Some(at) => self.tallies.remove(at),
            None => Tally {
                scope: scope.to_string(),
                by: Maker::from(by),
                times: Vec::new(),
            },
        };
        tally.by = Maker::from(by);
        tally.times.push(now);
        self.tallies.push(tally);
        let over = self.tallies.len().saturating_sub(TALLIES);
        self.tallies.drain(..over);
    }
}

fn load(file: &Path) -> Result<Value, String> {
    let unread = |why: String| format!("cannot read {}: {why}; fix or remove it", file.display());
    if fs::metadata(file).is_ok_and(|kept| kept.len() > BYTES) {
        return Err(unread("it is too large".to_string()));
    }
    match fs::read_to_string(file) {
        Ok(read) => match json::parse(&read).map_err(unread)? {
            all @ Value::Object(_) => Ok(all),
            _ => Err(unread("it is not an object".to_string())),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Value::Object(Vec::new())),
        Err(error) => Err(unread(error.to_string())),
    }
}

fn of(all: &Value, squad: &str) -> Kept {
    all.get(squad).map(Kept::read).unwrap_or_default()
}

fn change<T>(
    data: &Path,
    squad: &str,
    work: impl FnOnce(&mut Kept) -> Result<T, String>,
) -> Result<T, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let file = data.join(FILE);
    let mut all = load(&file)?;
    let before = of(&all, squad);
    let mut kept = before.clone();
    let done = work(&mut kept)?;
    if kept == before {
        return Ok(done);
    }
    if let Value::Object(squads) = &mut all {
        squads.retain(|(each, _)| each != squad);
        if kept != Kept::default() {
            squads.push((squad.to_string(), kept.value()));
        }
    }
    write_whole(&file, &all.to_json())?;
    Ok(done)
}

pub fn rules(data: &Path, squad: &str) -> Result<Vec<Rule>, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(of(&load(&data.join(FILE))?, squad).rules)
}

pub fn tallies(data: &Path, (squad, now): (&str, u64), scope: &str) -> Result<Vec<Tally>, String> {
    let _held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = of(&load(&data.join(FILE))?, squad).recent(now);
    let enough = |tally: &Tally| tally.scope == scope && tally.times.len() >= ENOUGH;
    Ok(kept.tallies.into_iter().filter(enough).collect())
}

pub fn accepted(
    data: &Path,
    (squad, now): (&str, u64),
    by: &Person,
    scope: &str,
) -> Result<(), String> {
    change(data, squad, |kept| {
        *kept = std::mem::take(kept).recent(now);
        kept.counted(by, scope, now);
        Ok(())
    })
}

pub fn dismissed(data: &Path, squad: &str, scope: &str) -> Result<(), String> {
    change(data, squad, |kept| {
        kept.tallies.retain(|tally| tally.scope != scope);
        Ok(())
    })
}

pub fn make(data: &Path, squad: &str, rule: Rule) -> Result<(), String> {
    change(data, squad, |kept| {
        *kept = std::mem::take(kept).recent(rule.at);
        let own = |tally: &Tally| tally.scope == rule.scope && tally.by.id == rule.by.id;
        let count = kept.tallies.iter().find(|tally| own(tally));
        if count.is_none_or(|tally| tally.times.len() < ENOUGH) {
            return Err(TOO_FEW.to_string());
        }
        let same = |each: &Rule| each.scope == rule.scope && each.by.id == rule.by.id;
        kept.rules.retain(|each| !same(each));
        if kept.rules.len() >= MOST {
            return Err(FULL.to_string());
        }
        kept.tallies.retain(|tally| !own(tally));
        kept.rules.push(rule);
        Ok(())
    })
}

pub fn remove(data: &Path, squad: &str, id: &str) -> Result<(), String> {
    change(data, squad, |kept| {
        kept.rules.retain(|rule| rule.id != id);
        Ok(())
    })
}

pub fn forget(data: &Path, squad: &str) -> Result<(), String> {
    change(data, squad, |kept| {
        *kept = Kept::default();
        Ok(())
    })
}

#[cfg(test)]
mod tests;

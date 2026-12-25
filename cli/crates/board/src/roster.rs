use crate::people::Person;
use crate::store::write_whole;
use crate::value::{object, string, text};
use json::Value;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

const FILE: &str = "people.json";
const LONGEST: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub id: String,
    pub name: String,
}

pub struct Roster {
    file: PathBuf,
    known: Mutex<Vec<Known>>,
}

impl Known {
    pub fn of(person: &Person) -> Known {
        Known {
            id: person.id.clone(),
            name: person.name.clone(),
        }
    }

    pub fn read(value: &Value) -> Option<Known> {
        let (id, name) = (text(value, "id"), text(value, "name"));
        let fits = |given: &str| given.chars().count() <= LONGEST;
        (!id.is_empty() && fits(id) && fits(name)).then(|| Known {
            id: id.to_string(),
            name: name.to_string(),
        })
    }

    pub fn value(&self) -> Value {
        object(vec![("id", string(&self.id)), ("name", string(&self.name))])
    }
}

impl Roster {
    pub fn open(data: &Path) -> Result<Roster, String> {
        let file = data.join(FILE);
        let unread =
            |why: String| format!("cannot read {}: {why}; fix or remove it", file.display());
        let known = match fs::read_to_string(&file) {
            Ok(read) => json::parse(&read).map_err(unread)?,
            Err(error) if error.kind() == ErrorKind::NotFound => Value::Array(Vec::new()),
            Err(error) => return Err(unread(error.to_string())),
        };
        let known = known.as_array().unwrap_or_default().iter();
        Ok(Roster {
            known: Mutex::new(known.filter_map(Known::read).collect()),
            file,
        })
    }

    fn held(&self) -> MutexGuard<'_, Vec<Known>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn meet(&self, person: &Person) {
        let Some(met) = Known::read(&Known::of(person).value()) else {
            return;
        };
        let mut known = self.held();
        match known.iter_mut().find(|each| each.id == met.id) {
            Some(kept) if *kept == met => return,
            Some(kept) => *kept = met,
            None => known.push(met),
        }
        let _ = self.keep(&known);
    }

    fn keep(&self, known: &[Known]) -> Result<(), String> {
        let all = Value::Array(known.iter().map(Known::value).collect());
        write_whole(&self.file, &all.to_json())
    }

    pub fn forget(&self, id: &str) -> Result<(), String> {
        let mut known = self.held();
        known.retain(|each| each.id != id);
        self.keep(&known)
    }

    pub fn all(&self) -> Vec<Known> {
        self.held().clone()
    }
}

#[cfg(test)]
mod tests;

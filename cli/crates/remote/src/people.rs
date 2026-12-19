use std::path::{Path, PathBuf};

use access::{Identity, Principal, Role};
use encoding::hmac::hmac_sha256;
use json::Value;

use crate::files::{self, same};
use crate::value::{object, string, text};

const FILE: &str = "people.json";
const LABEL: &str = "access key ";
const LONGEST: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub role: Role,
    digest: String,
}

impl Person {
    fn read(value: &Value) -> Option<Person> {
        let (name, digest) = (text(value, "name"), text(value, "digest"));
        let role = Role::named(text(value, "role"))?;
        (!name.is_empty() && !digest.is_empty()).then(|| Person {
            name: name.to_string(),
            role,
            digest: digest.to_string(),
        })
    }

    fn value(&self) -> Value {
        object(vec![
            ("name", string(self.name.as_str())),
            ("role", string(self.role.name())),
            ("digest", string(self.digest.as_str())),
        ])
    }
}

fn digest(home: &Path, key: &str) -> Result<String, String> {
    let secret = files::secret(home)?;
    let derived = hmac_sha256(secret.as_bytes(), format!("{LABEL}{key}").as_bytes());
    Ok(derived.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn all(home: &Path) -> Vec<Person> {
    let kept = files::load(home, FILE);
    let list = kept.as_array().unwrap_or_default();
    list.iter().filter_map(Person::read).collect()
}

fn keep(home: &Path, people: &[Person]) -> Result<(), String> {
    let value = Value::Array(people.iter().map(Person::value).collect());
    files::store(home, FILE, &value)
}

fn fits(name: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '@');
    !name.is_empty() && name.chars().count() <= LONGEST && name.chars().all(plain)
}

pub fn add(home: &Path, name: &str, role: Role) -> Result<String, String> {
    if !fits(name) {
        return Err(format!(
            "a name is up to {LONGEST} letters, digits, dots, hyphens, underscores or @"
        ));
    }
    let mut people = all(home);
    let taken = people.iter().any(|each| each.name == name);
    if taken || name == Role::Owner.name() {
        return Err(format!("{name} already has access; remove it first"));
    }
    let key = files::fresh_key()?;
    people.push(Person {
        name: name.to_string(),
        role,
        digest: digest(home, &key)?,
    });
    keep(home, &people)?;
    Ok(key)
}

pub fn remove(home: &Path, name: &str) -> Result<(), String> {
    let mut people = all(home);
    let before = people.len();
    people.retain(|each| each.name != name);
    if people.len() == before {
        return Err(format!("nobody named {name} has access"));
    }
    keep(home, &people)
}

pub struct Keyed {
    pub home: PathBuf,
}

impl Identity for Keyed {
    fn identify(&self, credential: &str) -> Option<Principal> {
        if same(credential, &files::key(&self.home).ok()?) {
            return Some(Principal::owner());
        }
        let given = digest(&self.home, credential).ok()?;
        let people = all(&self.home);
        let found = people.iter().find(|each| same(&each.digest, &given))?;
        Some(Principal {
            id: found.name.clone(),
            name: found.name.clone(),
            role: found.role,
        })
    }
}

#[cfg(test)]
mod tests;

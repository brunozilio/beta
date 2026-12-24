use std::path::{Path, PathBuf};

use access::{Identity, Passkey, Principal, Role};
use encoding::hmac::hmac_sha256;
use json::Value;

pub use passkeys::drop_named;
pub use password::set as password;
pub use standing::{admit, assign};

use crate::files::{self, same};
use crate::value::{object, string, text};

pub mod barred;
mod marks;
mod passkeys;
mod password;
pub mod profiles;
mod standing;

const FILE: &str = "people.json";
const LABEL: &str = "access key ";
const LONGEST: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub role: Role,
    digest: String,
    password: String,
    pub passkeys: Vec<Passkey>,
    pub off: bool,
}

impl Person {
    fn read(value: &Value) -> Option<Person> {
        let (name, digest) = (text(value, "name"), text(value, "digest"));
        let password = text(value, "password");
        let role = Role::named(text(value, "role"))?;
        let enters = !digest.is_empty() || !password.is_empty();
        (!name.is_empty() && enters).then(|| Person {
            name: name.to_string(),
            role,
            digest: digest.to_string(),
            password: password.to_string(),
            passkeys: passkeys::read(value),
            off: value.get("off") == Some(&Value::Bool(true)),
        })
    }

    pub fn enters(&self) -> bool {
        !self.digest.is_empty() || !self.password.is_empty()
    }

    fn principal(&self) -> Principal {
        Principal {
            id: self.name.clone(),
            name: self.name.clone(),
            role: self.role,
        }
    }

    fn value(&self) -> Value {
        let mut fields = vec![
            ("name", string(self.name.as_str())),
            ("role", string(self.role.name())),
            ("digest", string(self.digest.as_str())),
            ("password", string(self.password.as_str())),
        ];
        if !self.passkeys.is_empty() {
            fields.push(("passkeys", passkeys::value(&self.passkeys)));
        }
        if self.off {
            fields.push(("off", Value::Bool(true)));
        }
        object(fields)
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

fn active(home: &Path) -> Vec<Person> {
    all(home).into_iter().filter(|each| !each.off).collect()
}

fn changed<T>(
    home: &Path,
    change: impl FnOnce(&mut Vec<Person>) -> Result<T, String>,
) -> Result<T, String> {
    let _changing = files::changing(home, FILE)?;
    let mut people = all(home);
    let done = change(&mut people)?;
    let value = Value::Array(people.iter().map(Person::value).collect());
    files::store(home, FILE, &value)?;
    Ok(done)
}

fn fits(name: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | '@');
    !name.is_empty() && name.chars().count() <= LONGEST && name.chars().all(plain)
}

fn named(name: &str) -> Result<(), String> {
    if fits(name) {
        return Ok(());
    }
    Err(format!(
        "a name is up to {LONGEST} letters, digits, dots, hyphens, underscores or @"
    ))
}

pub fn add(home: &Path, name: &str, role: Role) -> Result<String, String> {
    named(name)?;
    changed(home, |people| {
        let taken = people.iter().any(|each| each.name == name);
        if taken || name == Role::Owner.name() {
            return Err(format!("{name} already has access; remove it first"));
        }
        let key = files::fresh_key()?;
        people.push(Person {
            name: name.to_string(),
            role,
            digest: digest(home, &key)?,
            password: String::new(),
            passkeys: Vec::new(),
            off: false,
        });
        Ok(key)
    })
}

pub fn remove(home: &Path, name: &str) -> Result<(), String> {
    changed(home, |people| {
        let before = people.len();
        people.retain(|each| each.name != name);
        match people.len() == before {
            true => Err(format!("nobody named {name} has access")),
            false => Ok(()),
        }
    })?;
    profiles::forget(home, name)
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
        let people = active(&self.home);
        let enters = |each: &&Person| {
            same(&each.digest, &given)
                || password::opens(&self.home, each, credential)
                || passkeys::opens(&self.home, each, credential)
        };
        people.iter().find(enters).map(Person::principal)
    }

    fn mark(&self, credential: &str) -> Option<String> {
        marks::mark(&self.home, credential)
    }

    fn marked(&self, mark: &str) -> Option<Principal> {
        marks::find(&self.home, mark)
    }

    fn known(&self, name: &str) -> Option<Principal> {
        let found = active(&self.home)
            .into_iter()
            .find(|each| each.name == name)?;
        Some(Principal {
            id: found.name.clone(),
            name: found.name,
            role: found.role,
        })
    }

    fn renew(&self, name: &str, password: &str) -> Result<(), String> {
        password::renew(&self.home, name, password)
    }

    fn signed(&self, name: &str, password: &str) -> Option<String> {
        let keyed = self.identify(password).filter(|found| found.name == name);
        match keyed {
            Some(_) => Some(password.to_string()),
            None => password::signed(&self.home, name, password),
        }
    }
}

#[cfg(test)]
mod tests;

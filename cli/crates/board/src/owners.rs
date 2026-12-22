use crate::card::Card;
use crate::people::Person;
use crate::store::{private_folder, write_whole};
use crate::value::{holds, object, string, text};
use access::Role;
use encoding::sha256::sha256_hex;
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = "permissions.json";
const FOLDER: &str = "accounts";
const NAMED: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowed {
    pub providers: bool,
    pub tools: bool,
    pub shared: bool,
}

impl Default for Allowed {
    fn default() -> Allowed {
        Allowed {
            providers: true,
            tools: true,
            shared: true,
        }
    }
}

impl Allowed {
    fn changed(self, given: &Value) -> Allowed {
        let flag = |name: &str, before: bool| match given.get(name) {
            Some(Value::Bool(now)) => *now,
            _ => before,
        };
        Allowed {
            providers: flag("providers", self.providers),
            tools: flag("tools", self.tools),
            shared: flag("shared", self.shared),
        }
    }

    pub fn load(data: &Path) -> Result<Allowed, String> {
        let file = data.join(FILE);
        if !file.exists() {
            return Ok(Allowed::default());
        }
        let read = fs::read_to_string(&file).map_err(|error| error.to_string());
        let read = read.and_then(|text| json::parse(&text));
        let none = Allowed {
            providers: false,
            tools: false,
            shared: false,
        };
        read.map(|given| none.changed(&given))
            .map_err(|why| format!("cannot read {}: {why}", file.display()))
    }

    pub fn keep(data: &Path, given: &Value) -> Result<Allowed, String> {
        let now = Allowed::load(data)?.changed(given);
        write_whole(&data.join(FILE), &now.value().to_json())?;
        Ok(now)
    }

    pub fn value(self) -> Value {
        object(vec![
            ("providers", Value::Bool(self.providers)),
            ("tools", Value::Bool(self.tools)),
            ("shared", Value::Bool(self.shared)),
        ])
    }

    pub fn to(self, owner: &Owner, sandboxed: bool) -> Allowed {
        if owner.manages {
            return Allowed {
                providers: true,
                tools: true,
                shared: true,
            };
        }
        Allowed {
            providers: self.providers && sandboxed,
            tools: self.tools && sandboxed,
            ..self
        }
    }
}

pub fn named(home: &Path, name: &str) -> Option<PathBuf> {
    let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    let whole = name.len() == NAMED && name.bytes().all(hex);
    whole.then(|| home.join(FOLDER).join(name))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub id: String,
    pub manages: bool,
    pub runs_it: bool,
}

impl Owner {
    pub fn of(card: &Card) -> Option<Owner> {
        let owner = card.0.get("owner").filter(|owner| holds(Some(owner)))?;
        let role = Role::named(text(owner, "role"));
        Some(Owner {
            id: text(owner, "id").to_string(),
            manages: role.is_some_and(|role| role >= Role::Admin),
            runs_it: role == Some(Role::Owner),
        })
    }

    pub fn from(person: &Person) -> Owner {
        Owner {
            id: person.id.clone(),
            manages: person.is_at_least(Role::Admin),
            runs_it: person.role == Role::Owner,
        }
    }

    pub fn folder(&self, home: &Path) -> PathBuf {
        let name = sha256_hex(self.id.as_bytes());
        home.join(FOLDER).join(&name[..NAMED])
    }

    pub fn lent(&self, home: &Path, allowed: Allowed) -> Result<String, String> {
        let folder = self.folder(home);
        private_folder(&folder)?;
        let told = object(vec![
            ("id", string(&self.id)),
            ("folder", string(folder.to_string_lossy())),
            ("providers", Value::Bool(allowed.providers)),
            ("tools", Value::Bool(allowed.tools)),
            ("shared", Value::Bool(allowed.shared)),
            ("manages", Value::Bool(self.manages)),
        ]);
        Ok(told.to_json())
    }
}

#[cfg(test)]
mod tests;

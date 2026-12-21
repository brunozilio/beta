use super::{Keyed, Person, active, all, changed};
use crate::files::{self, same};
use crate::value::{number, object, string, text, whole};
use access::{Passkey, Passkeys};
use encoding::base64;
use encoding::hmac::hmac_sha256;
use json::Value;
use std::path::Path;

const LABEL: &str = "passkey entry ";
const HANDLE: &str = "passkey person ";
const MOST: usize = 20;
const LONGEST: usize = 64;

pub(super) fn read(person: &Value) -> Vec<Passkey> {
    let list = person.get("passkeys").and_then(Value::as_array);
    let each = |value: &Value| {
        let moment = |name: &str| whole(value, name).unwrap_or(0);
        let count = u32::try_from(moment("count")).ok()?;
        let key = base64::decode(text(value, "key")).ok()?;
        let id = text(value, "id");
        (!id.is_empty() && !key.is_empty()).then(|| Passkey {
            id: id.to_string(),
            key,
            name: text(value, "name").to_string(),
            count,
            added: moment("added"),
            used: moment("used"),
        })
    };
    list.unwrap_or_default().iter().filter_map(each).collect()
}

pub(super) fn value(passkeys: &[Passkey]) -> Value {
    let each = |passkey: &Passkey| {
        object(vec![
            ("id", string(passkey.id.as_str())),
            ("key", string(base64::encode_url(&passkey.key))),
            ("name", string(passkey.name.as_str())),
            ("count", number(u64::from(passkey.count))),
            ("added", number(passkey.added)),
            ("used", number(passkey.used)),
        ])
    };
    Value::Array(passkeys.iter().map(each).collect())
}

fn marked(home: &Path, label: &str) -> Option<[u8; 32]> {
    let secret = files::secret(home).ok()?;
    Some(hmac_sha256(secret.as_bytes(), label.as_bytes()))
}

fn entry(home: &Path, person: &str, passkey: &Passkey) -> Option<String> {
    let key = base64::encode_url(&passkey.key);
    let derived = marked(home, &format!("{LABEL}{person} {} {key}", passkey.id))?;
    Some(derived.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(super) fn entries(home: &Path, person: &Person) -> Vec<String> {
    let opened = |passkey: &Passkey| entry(home, &person.name, passkey);
    person.passkeys.iter().filter_map(opened).collect()
}

pub(super) fn opens(home: &Path, person: &Person, credential: &str) -> bool {
    let entries = entries(home, person);
    entries.iter().any(|entry| same(entry, credential))
}

fn called(name: &str, taken: &[Passkey]) -> String {
    let plain: String = name.chars().filter(|c| !c.is_control()).collect();
    let short: String = plain.trim().chars().take(LONGEST).collect();
    let name = if short.is_empty() { "Passkey" } else { &short };
    let free = |name: &str| taken.iter().all(|each| each.name != name);
    if free(name) {
        return name.to_string();
    }
    let numbered = (2..).map(|at| format!("{name} {at}"));
    numbered
        .into_iter()
        .find(|each| free(each))
        .unwrap_or_default()
}

pub fn drop_named(home: &Path, person: &str, passkey: Option<&str>) -> Result<(), String> {
    changed(home, |people| {
        let found = people.iter_mut().find(|each| each.name == person);
        let found = found.ok_or_else(|| format!("nobody named {person} has access"))?;
        let before = found.passkeys.len();
        found
            .passkeys
            .retain(|each| passkey.is_some_and(|name| each.name != name));
        match found.passkeys.len() == before {
            true => Err(format!("{person} has no such passkey")),
            false => Ok(()),
        }
    })
}

impl Passkeys for Keyed {
    fn handle(&self, person: &str) -> Option<Vec<u8>> {
        all(&self.home).iter().find(|each| each.name == person)?;
        marked(&self.home, &format!("{HANDLE}{person}")).map(|handle| handle.to_vec())
    }

    fn of(&self, person: &str) -> Vec<Passkey> {
        let people = all(&self.home);
        let found = people.into_iter().find(|each| each.name == person);
        found.map(|each| each.passkeys).unwrap_or_default()
    }

    fn keep(&self, person: &str, passkey: Passkey) -> Result<(), String> {
        changed(&self.home, |people| {
            let mut held = people.iter().flat_map(|each| &each.passkeys);
            if held.any(|each| each.id == passkey.id) {
                return Err("this passkey is already in use here".to_string());
            }
            let found = people.iter_mut().find(|each| each.name == person);
            let found = found.ok_or_else(|| format!("nobody named {person} has access"))?;
            if found.passkeys.len() >= MOST {
                return Err(format!("a person has {MOST} passkeys at most; remove one"));
            }
            let name = called(&passkey.name, &found.passkeys);
            found.passkeys.push(Passkey { name, ..passkey });
            Ok(())
        })
    }

    fn forget(&self, person: &str, id: &str) -> Result<(), String> {
        changed(&self.home, |people| {
            let found = people.iter_mut().find(|each| each.name == person);
            let found = found.ok_or_else(|| format!("nobody named {person} has access"))?;
            let before = found.passkeys.len();
            found.passkeys.retain(|each| each.id != id);
            match found.passkeys.len() == before {
                true => Err("that passkey is already gone".to_string()),
                false => Ok(()),
            }
        })
    }

    fn find(&self, id: &str) -> Option<(String, Passkey)> {
        let mut people = active(&self.home).into_iter();
        people.find_map(|person| {
            let found = person.passkeys.into_iter().find(|each| each.id == id)?;
            Some((person.name, found))
        })
    }

    fn used(&self, id: &str, count: u32, at: u64) -> Result<String, String> {
        changed(&self.home, |people| {
            let gone = || "that passkey does not open this server".to_string();
            let mut pairs = people.iter_mut().flat_map(|person| {
                let name = &person.name;
                person.passkeys.iter_mut().map(move |each| (name, each))
            });
            let (person, found) = pairs.find(|(_, each)| each.id == id).ok_or_else(gone)?;
            if !found.goes_on(count) {
                return Err("this passkey was copied; remove it and add another".to_string());
            }
            found.count = count;
            found.used = at;
            entry(&self.home, person, found).ok_or_else(gone)
        })
    }
}

#[cfg(test)]
mod tests;

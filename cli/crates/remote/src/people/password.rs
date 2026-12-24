use super::{Person, active, changed, named};
use crate::files::{self, same};
use access::Role;
use encoding::hmac::hmac_sha256;
use encoding::pbkdf2::pbkdf2_sha256;
use std::path::Path;

const ROUNDS: u32 = if cfg!(test) { 10 } else { 600_000 };
const SHORTEST: usize = 10;
const LONGEST: usize = 256;
const LABEL: &str = "password entry ";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn derived(password: &str, salt: &str, rounds: u32) -> String {
    let hash = pbkdf2_sha256(password.as_bytes(), salt.as_bytes(), rounds);
    format!("{rounds}:{salt}:{}", hex(&hash))
}

fn matches(kept: &str, password: &str) -> bool {
    let mut parts = kept.split(':');
    let rounds = parts.next().and_then(|rounds| rounds.parse().ok());
    let salt = parts.next().unwrap_or("");
    let given = derived(password, salt, rounds.unwrap_or(ROUNDS));
    rounds.is_some() && same(kept, &given)
}

pub(super) fn entry(home: &Path, person: &Person) -> Option<String> {
    if person.password.is_empty() {
        return None;
    }
    let secret = files::secret(home).ok()?;
    let labelled = format!("{LABEL}{} {}", person.name, person.password);
    Some(hex(&hmac_sha256(secret.as_bytes(), labelled.as_bytes())))
}

pub(super) fn opens(home: &Path, person: &Person, credential: &str) -> bool {
    entry(home, person).is_some_and(|entry| same(&entry, credential))
}

pub(super) fn signed(home: &Path, name: &str, password: &str) -> Option<String> {
    if password.len() > LONGEST {
        return None;
    }
    let people = active(home);
    let found = people.iter().find(|each| each.name == name);
    let kept = found.map_or("", |each| each.password.as_str());
    let right = matches(kept, password);
    found.filter(|_| right).and_then(|each| entry(home, each))
}

pub fn renew(home: &Path, name: &str, password: &str) -> Result<(), String> {
    set(home, name, None, password)?;
    changed(home, |people| {
        let own = people.iter_mut().find(|each| each.name == name);
        own.into_iter().for_each(|each| each.digest.clear());
        Ok(())
    })
}

pub fn set(home: &Path, name: &str, role: Option<Role>, password: &str) -> Result<(), String> {
    named(name)?;
    if name == Role::Owner.name() {
        return Err(format!("{name} is not a person's name; choose another"));
    }
    if password.chars().count() < SHORTEST || password.len() > LONGEST {
        return Err(format!(
            "a password has {SHORTEST} characters or more, up to {LONGEST}"
        ));
    }
    let kept = derived(password, &files::fresh_key()?, ROUNDS);
    changed(home, |people| {
        match people.iter_mut().find(|each| each.name == name) {
            Some(person) => person.password = kept,
            None => people.push(Person {
                name: name.to_string(),
                role: role
                    .ok_or_else(|| format!("nobody named {name} has access; say the role too"))?,
                digest: String::new(),
                password: kept,
                passkeys: Vec::new(),
                off: false,
            }),
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests;

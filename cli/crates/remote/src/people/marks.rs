use super::{Person, active, digest, passkeys, password};
use crate::files::{self, same};
use access::{Principal, Role};
use encoding::hmac::hmac_sha256;
use std::path::Path;

const LABEL: &str = "entry mark ";

fn grounds(home: &Path, person: &Person) -> Vec<String> {
    let key = Some(person.digest.clone()).filter(|digest| !digest.is_empty());
    let password = password::entry(home, person);
    let passkeys = passkeys::entries(home, person);
    key.into_iter().chain(password).chain(passkeys).collect()
}

fn marked(home: &Path, who: &str, ground: &str) -> Option<String> {
    let secret = files::secret(home).ok()?;
    let labelled = format!("{LABEL}{who} {ground}");
    let derived = hmac_sha256(secret.as_bytes(), labelled.as_bytes());
    Some(derived.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn owner(home: &Path) -> Option<String> {
    marked(home, Role::Owner.name(), &files::key(home).ok()?)
}

pub(super) fn mark(home: &Path, credential: &str) -> Option<String> {
    if same(credential, &files::key(home).ok()?) {
        return owner(home);
    }
    let given = digest(home, credential).ok()?;
    active(home).iter().find_map(|person| {
        let used = |ground: &&String| match **ground == person.digest {
            true => same(ground, &given),
            false => same(ground, credential),
        };
        let grounds = grounds(home, person);
        marked(home, &person.name, grounds.iter().find(used)?)
    })
}

pub(super) fn find(home: &Path, mark: &str) -> Option<Principal> {
    if same(&owner(home)?, mark) {
        return Some(Principal::owner());
    }
    let people = active(home);
    let holds = |person: &&Person| {
        let grounds = grounds(home, person);
        let mut marks = grounds
            .iter()
            .filter_map(|ground| marked(home, &person.name, ground));
        marks.any(|each| same(&each, mark))
    };
    people.iter().find(holds).map(Person::principal)
}

#[cfg(test)]
mod tests;

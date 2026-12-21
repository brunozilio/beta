use super::{Person, changed};
use access::Role;
use std::path::Path;

const LAST: &str =
    "keep at least one active administrator: make another person an administrator first";

fn leads(person: &Person) -> bool {
    person.role == Role::Admin && !person.off
}

fn changing(
    home: &Path,
    name: &str,
    change: impl FnOnce(&mut Person) -> Result<(), String>,
) -> Result<(), String> {
    changed(home, |people| {
        let leading = people.iter().filter(|each| leads(each)).count();
        let found = people.iter_mut().find(|each| each.name == name);
        let found = found.ok_or_else(|| format!("nobody named {name} has access"))?;
        let led = leads(found);
        change(found)?;
        match led && !leads(found) && leading == 1 {
            true => Err(LAST.to_string()),
            false => Ok(()),
        }
    })
}

pub fn assign(home: &Path, name: &str, role: Role) -> Result<(), String> {
    if role == Role::Owner {
        return Err(
            "the owner is whoever holds this computer's key; choose another role".to_string(),
        );
    }
    changing(home, name, |person| {
        person.role = role;
        Ok(())
    })
}

pub fn admit(home: &Path, name: &str, active: bool) -> Result<(), String> {
    changing(home, name, |person| {
        person.off = !active;
        Ok(())
    })
}

#[cfg(test)]
mod tests;

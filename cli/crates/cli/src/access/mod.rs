use crate::trail::by_hand;
use access::Role;
use remote::people;
use std::io::Write;
use std::path::Path;
use words::tr;

const ACCESS: &str = "access";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    List,
    Add(String, Role),
    Remove(String),
    Password(String, Option<Role>),
}

fn help() -> String {
    tr!(
        "{0} access list shows who may enter this server; {0} access add <name> viewer|approver|operator|admin gives someone a password of their own, to watch, also to approve or to do everything; {0} access remove <name> takes it back and signs them out; {0} access password <name> [role] reads a password for them from the standard input.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let [first, rest @ ..] = args else {
        return Ok(None);
    };
    if first != ACCESS {
        return Ok(None);
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["list"] => Ok(Some(Asked::List)),
        [
            "add",
            name,
            role @ ("viewer" | "approver" | "operator" | "admin"),
        ] => {
            let role = Role::named(role).ok_or_else(help)?;
            Ok(Some(Asked::Add((*name).to_string(), role)))
        }
        ["password", name] => Ok(Some(Asked::Password((*name).to_string(), None))),
        [
            "password",
            name,
            role @ ("viewer" | "approver" | "operator" | "admin"),
        ] => Ok(Some(Asked::Password(
            (*name).to_string(),
            Role::named(role),
        ))),
        ["remove", name] => Ok(Some(Asked::Remove((*name).to_string()))),
        _ => Err(help()),
    }
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    local::private_folder(Path::new(&home))?;
    let said = told(asked, Path::new(&home))?;
    let _ = writeln!(std::io::stdout(), "{said}");
    Ok(())
}

fn given() -> Result<String, String> {
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .map_err(|error| format!("cannot read the password: {error}"))?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

fn told(asked: &Asked, home: &Path) -> Result<String, String> {
    match asked {
        Asked::List => {
            let people = people::all(home);
            if people.is_empty() {
                return Ok(tr!("Only you have access.").to_string());
            }
            let line = |each: &people::Person| format!("{}  {}", each.name, each.role.name());
            Ok(people.iter().map(line).collect::<Vec<_>>().join("\n"))
        }
        Asked::Add(name, role) => {
            let key = people::add(home, name, *role)?;
            by_hand(home, "access add", &[("person", name), ("as", role.name())]);
            Ok(tr!(
                "{} signs in with this password, shown only now: {}",
                name,
                key
            ))
        }
        Asked::Password(name, role) => {
            people::password(home, name, *role, &given()?)?;
            let role = role.map_or("", Role::name);
            by_hand(home, "access password", &[("person", name), ("as", role)]);
            Ok(tr!("{} signs in with the new password.", name))
        }
        Asked::Remove(name) => {
            people::remove(home, name)?;
            by_hand(home, "access remove", &[("person", name)]);
            Ok(tr!("{} has no access any more.", name))
        }
    }
}

#[cfg(test)]
mod tests;

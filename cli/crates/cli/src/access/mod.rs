use crate::trail::by_hand;
use access::Role;
use remote::people;
use std::io::Write;
use std::path::Path;
use words::tr;

const ACCESS: &str = "access";
const ALL: &str = "all";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    List,
    Add(String, Role),
    Remove(String),
    Password(String, Option<Role>),
    Passkeys(String),
    NoPasskey(String, Option<String>),
}

fn help() -> String {
    tr!(
        "{0} access list shows who may reach the sessions of this computer; {0} access add <name> viewer|approver|operator|admin gives someone a key of their own, to watch, also to approve or to do everything; {0} access remove <name> takes it back and disconnects them; {0} access password <name> [role] reads a password for them from the standard input; {0} access passkeys <name> lists their passkeys, and remove <passkey> or remove all after it takes them away.",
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
        ["passkeys", name] => Ok(Some(Asked::Passkeys((*name).to_string()))),
        ["passkeys", name, "remove", passkey @ ..] if !passkey.is_empty() => {
            let passkey = passkey.join(" ");
            let one = (passkey != ALL).then_some(passkey);
            Ok(Some(Asked::NoPasskey((*name).to_string(), one)))
        }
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
            let line = |each: &people::Person| {
                let passkeys = match each.passkeys.len() {
                    0 => String::new(),
                    count => format!("  {}", tr!("passkeys: {}", count)),
                };
                format!("{}  {}{passkeys}", each.name, each.role.name())
            };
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
        Asked::Passkeys(name) => {
            let people = people::all(home);
            let found = people.iter().find(|each| each.name == *name);
            let found = found.ok_or_else(|| format!("nobody named {name} has access"))?;
            if found.passkeys.is_empty() {
                return Ok(tr!("{} has no passkeys.", name));
            }
            let names = found.passkeys.iter().map(|each| each.name.as_str());
            Ok(names.collect::<Vec<_>>().join("\n"))
        }
        Asked::NoPasskey(name, passkey) => {
            people::drop_named(home, name, passkey.as_deref())?;
            by_hand(home, "access passkey remove", &[("person", name)]);
            Ok(tr!("That no longer opens this server for {}.", name))
        }
        Asked::Remove(name) => {
            people::remove(home, name)?;
            by_hand(home, "access remove", &[("person", name)]);
            if remote::running(home) {
                remote::dismiss(home, name)?;
            }
            Ok(tr!("{} has no access any more.", name))
        }
    }
}

#[cfg(test)]
mod tests;

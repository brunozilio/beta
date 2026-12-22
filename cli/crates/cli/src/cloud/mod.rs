use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use words::tr;

const CLOUD: &str = "cloud";
const NOW: &str = "--now";
const VERBS: [&str; 7] = [
    "install",
    "update",
    "start",
    "stop",
    "status",
    "password",
    "uninstall",
];

fn help() -> String {
    tr!(
        "{0} cloud install sets up a server step by step, on this machine or on another one over SSH; {0} cloud update, start, stop and status look after it; {0} cloud password changes who signs in; {0} cloud uninstall removes it and keeps the data.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Vec<String>>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [CLOUD, verb] if VERBS.contains(verb) => Ok(Some(vec![(*verb).to_string()])),
        [CLOUD, "update", NOW] => Ok(Some(vec!["update".to_string(), NOW.to_string()])),
        [CLOUD, ..] => Err(help()),
        _ => Ok(None),
    }
}

fn elsewhere(verb: &str, own: &Path, (server, unit): (&Path, &Path)) -> bool {
    let (Ok(own), Ok(server)) = (own.canonicalize(), server.canonicalize()) else {
        return false;
    };
    !["install", "update"].contains(&verb) && unit.exists() && own != server
}

pub fn run(words: &[String]) -> Result<(), String> {
    let name = sys::brand::name();
    let server = PathBuf::from(format!("/usr/local/bin/{name}"));
    let unit = PathBuf::from(format!("/etc/systemd/system/{name}.service"));
    let verb = words.first().map_or("", String::as_str);
    let own = std::env::current_exe().unwrap_or_default();
    if elsewhere(verb, &own, (&server, &unit)) {
        let failed = Command::new(&server).arg(CLOUD).args(words).exec();
        return Err(format!("cannot run {}: {failed}", server.display()));
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    crate::installer::run(&words, &[])
}

#[cfg(test)]
mod tests;

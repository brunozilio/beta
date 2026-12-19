use std::io::Write;
use std::process::{Command, Stdio};
use words::tr;

const CLOUD: &str = "cloud";
const SCRIPT: &str = include_str!("../../../../../scripts/install.sh");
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

pub fn asked(args: &[String]) -> Result<Option<String>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [CLOUD, verb] if VERBS.contains(verb) => Ok(Some((*verb).to_string())),
        [CLOUD, ..] => Err(help()),
        _ => Ok(None),
    }
}

fn script() -> String {
    let repository = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/");
    SCRIPT
        .replace("@name@", sys::brand::name())
        .replace("@repository@", repository)
}

pub fn run(verb: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot run the installer: {error}");
    let mut child = Command::new("sh")
        .args(["-s", "--", verb])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(script().as_bytes()).map_err(failed)?;
    }
    match child.wait().map_err(failed)?.success() {
        true => Ok(()),
        false => {
            Err(tr!("The step above did not finish; fix it and run the command again.").to_string())
        }
    }
}

#[cfg(test)]
mod tests;

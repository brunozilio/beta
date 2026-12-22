use std::io::Write;
use std::process::{Command, Stdio};
use words::tr;

const SCRIPT: &str = include_str!("../../../../scripts/install.sh");

pub(crate) fn script() -> String {
    let repository = env!("CARGO_PKG_REPOSITORY").trim_start_matches("https://github.com/");
    SCRIPT
        .replace("@name@", sys::brand::name())
        .replace("@repository@", repository)
        .replace("@version@", concat!("v", env!("CARGO_PKG_VERSION")))
}

pub(crate) fn run(words: &[&str], variables: &[(&str, &str)]) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("cannot run the installer: {error}");
    let mut child = Command::new("sh")
        .args(["-s", "--"])
        .args(words)
        .env_remove("INSTALL_INTO")
        .env_remove("INSTALL_HAS")
        .envs(variables.iter().copied())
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

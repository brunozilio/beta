use std::path::PathBuf;
use words::tr;

const UPDATE: &str = "update";
const HAS: &str = concat!("v", env!("CARGO_PKG_VERSION"));

fn help() -> String {
    tr!(
        "{0} update brings this program to the latest version; for the server, use {0} cloud update.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<bool, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [UPDATE] => Ok(true),
        [UPDATE, ..] => Err(help()),
        _ => Ok(false),
    }
}

fn folder() -> Result<PathBuf, String> {
    let failed = |error: String| tr!("Cannot find this program to update it: {}", error);
    let program = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(|error| failed(error.to_string()))?;
    match program.parent() {
        Some(folder) => Ok(folder.to_path_buf()),
        None => Err(failed(program.display().to_string())),
    }
}

pub fn run() -> Result<(), String> {
    let folder = folder()?;
    crate::installer::run(
        &[],
        &[
            ("INSTALL_INTO", &folder.to_string_lossy()),
            ("INSTALL_HAS", HAS),
        ],
    )
}

#[cfg(test)]
mod tests;

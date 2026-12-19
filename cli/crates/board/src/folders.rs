use crate::git::repositories;
use crate::machine::Programs;
use crate::value::{figure, object, string};
use json::Value;
use std::path::{Path, PathBuf};

const ASKED: &str = "POSIX path of (choose folder with prompt \"Choose a folder for the project\")";

fn picker() -> Vec<&'static str> {
    if cfg!(target_os = "macos") {
        return vec!["osascript", "-e", ASKED];
    }
    vec![
        "zenity",
        "--file-selection",
        "--directory",
        "--title=Choose a folder for the project",
    ]
}

pub fn can_pick(programs: &Programs) -> bool {
    picker()
        .first()
        .is_some_and(|program| programs.finds(program))
}

pub fn picked(programs: &Programs) -> Result<Option<String>, String> {
    if !can_pick(programs) {
        return Err("no folder picker here; type the path".to_string());
    }
    let ran = programs.run(&picker(), Path::new("/"));
    let path = ran.out.trim();
    let path = match path.strip_suffix('/') {
        Some(rest) if !rest.is_empty() => rest,
        _ => path,
    };
    Ok((ran.ok && !path.is_empty()).then(|| path.to_string()))
}

fn host_of(programs: &Programs, path: &Path) -> String {
    let ran = programs.run(&["git", "remote", "get-url", "origin"], path);
    let url = ran.out.trim();
    let url = url.split_once("://").map_or(url, |(_, rest)| rest);
    let first = url.split('/').next().unwrap_or("");
    let named = first.rsplit('@').next().unwrap_or("");
    named.split(':').next().unwrap_or("").to_lowercase()
}

pub fn looked(programs: &Programs, given: &str) -> Value {
    let given = given.trim();
    let home = programs.variable("HOME").unwrap_or("~");
    let path = match given.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            PathBuf::from(format!("{home}{rest}"))
        }
        _ => PathBuf::from(given),
    };
    let told = |(exists, git): (bool, bool), host: String, repos: usize| {
        object(vec![
            ("path", string(path.to_string_lossy())),
            ("exists", Value::Bool(exists)),
            ("git", Value::Bool(git)),
            ("host", string(host)),
            ("repos", figure(repos as u64)),
        ])
    };
    if !path.is_absolute() || !path.is_dir() {
        return told((false, false), String::new(), 0);
    }
    if path.join(".git").exists() {
        return told((true, true), host_of(programs, &path), 1);
    }
    told((true, false), String::new(), repositories(&path).len())
}

#[cfg(test)]
mod tests;

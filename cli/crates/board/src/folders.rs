use crate::git::repositories;
use crate::machine::Programs;
use crate::value::{figure, object, string};
use json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const MOST: usize = 1000;

fn expanded(programs: &Programs, given: &str) -> PathBuf {
    let home = programs.variable("HOME").unwrap_or("/");
    match given.strip_prefix('~') {
        _ if given.is_empty() => PathBuf::from(home),
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            PathBuf::from(format!("{home}{rest}"))
        }
        _ => PathBuf::from(given),
    }
}

fn shown(path: &Path) -> Value {
    let name = path.file_name().unwrap_or(path.as_os_str());
    object(vec![
        ("name", string(name.to_string_lossy())),
        ("path", string(path.to_string_lossy())),
        ("git", Value::Bool(path.join(".git").exists())),
    ])
}

pub fn within(programs: &Programs, given: &str) -> Result<Value, String> {
    let asked = expanded(programs, given.trim());
    let path = asked
        .canonicalize()
        .ok()
        .filter(|path| asked.is_absolute() && path.is_dir())
        .ok_or_else(|| format!("{} is not a folder here", asked.display()))?;
    let entries =
        fs::read_dir(&path).map_err(|error| format!("cannot open {}: {error}", path.display()))?;
    let hidden = |path: &Path| {
        let name = path.file_name().map(|name| name.to_string_lossy());
        name.is_none_or(|name| name.starts_with('.'))
    };
    let mut folders: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| !hidden(path) && path.is_dir())
        .collect();
    folders.sort_by_cached_key(|path| path.to_string_lossy().to_lowercase());
    folders.truncate(MOST);
    let parent = path.parent().map(|parent| string(parent.to_string_lossy()));
    Ok(object(vec![
        ("path", string(path.to_string_lossy())),
        ("parent", parent.unwrap_or(Value::Null)),
        (
            "folders",
            Value::Array(folders.iter().map(|path| shown(path)).collect()),
        ),
    ]))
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
    let path = expanded(programs, given.trim());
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

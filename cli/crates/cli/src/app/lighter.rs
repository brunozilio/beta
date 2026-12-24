use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use toolbox::tasks::repositories;

pub const DEBUG: &str = "CARGO_PROFILE_DEV_DEBUG";
const LINES: &str = "1";
const PROFILES: [&str; 2] = ["dev", "test"];
const CONFIGS: [&str; 2] = ["config.toml", "config"];
const MANIFEST: &str = "Cargo.toml";
const DEEP: usize = 4;
const MOST: usize = 4_000;

fn chosen(file: &Path) -> bool {
    let Ok(text) = fs::read_to_string(file) else {
        return false;
    };
    let Ok(read) = toml::parse(&text) else {
        return text.contains("debug");
    };
    let has = |table: Option<&Value>, name: &str| table.is_some_and(|t| t.get(name).is_some());
    let own = |profile| read.get("profile").and_then(|all| all.get(profile));
    has(read.get("env"), DEBUG) || PROFILES.iter().any(|profile| has(own(profile), "debug"))
}

fn configured(folder: &Path) -> bool {
    CONFIGS.iter().any(|name| chosen(&folder.join(name)))
}

fn walked(folder: &Path, deep: usize, left: &mut usize) -> bool {
    if chosen(&folder.join(MANIFEST)) || configured(&folder.join(".cargo")) {
        return true;
    }
    if deep == 0 {
        return false;
    }
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let plain = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !plain || name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if *left == 0 {
            return true;
        }
        *left -= 1;
        if walked(&entry.path(), deep - 1, left) {
            return true;
        }
    }
    false
}

fn own(variables: &[(String, String)]) -> Option<PathBuf> {
    let named = |wanted: &str| {
        let mut all = variables.iter().filter(|(name, _)| name == wanted);
        all.next().map(|(_, value)| PathBuf::from(value))
    };
    named("CARGO_HOME").or_else(|| named("HOME").map(|home| home.join(".cargo")))
}

pub fn built(home: &Path, root: &Path, variables: &[(String, String)]) -> Vec<(String, String)> {
    let trees = repositories(home, root);
    let mut left = MOST;
    if trees.is_empty()
        || variables.iter().any(|(name, _)| name == DEBUG)
        || own(variables).is_some_and(|own| configured(&own))
        || trees
            .iter()
            .any(|tree| walked(Path::new(tree), DEEP, &mut left))
    {
        return Vec::new();
    }
    vec![(DEBUG.to_string(), LINES.to_string())]
}

#[cfg(test)]
mod tests;

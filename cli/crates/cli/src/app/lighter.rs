use json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use toolbox::tasks::repositories;

pub const NAMES: [&str; 2] = ["CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG"];
const VALUES: [&str; 2] = ["0", "1"];
const SAID: [&str; 4] = [
    "CARGO_INCREMENTAL",
    "CARGO_BUILD_INCREMENTAL",
    "CARGO_PROFILE_DEV_INCREMENTAL",
    "CARGO_PROFILE_DEV_DEBUG",
];
const PROFILES: [&str; 2] = ["dev", "test"];
const CONFIGS: [&str; 2] = ["config.toml", "config"];
const MANIFEST: &str = "Cargo.toml";
const DEEP: usize = 4;
const MOST: usize = 4_000;

#[derive(Default)]
struct Chosen {
    incremental: bool,
    debug: bool,
}

impl Chosen {
    fn read(&mut self, file: &Path) {
        let Ok(text) = fs::read_to_string(file) else {
            return;
        };
        let Ok(read) = toml::parse(&text) else {
            self.incremental |= text.contains("incremental");
            self.debug |= text.contains("debug");
            return;
        };
        let has = |table: Option<&Value>, name: &str| table.is_some_and(|t| t.get(name).is_some());
        for profile in PROFILES {
            let own = read.get("profile").and_then(|all| all.get(profile));
            self.incremental |= has(own, "incremental");
            self.debug |= has(own, "debug");
        }
        self.incremental |= has(read.get("build"), "incremental");
        let named = |name: &str| has(read.get("env"), name);
        self.incremental |= SAID[..3].iter().any(|name| named(name));
        self.debug |= named(SAID[3]);
    }

    fn configured(&mut self, folder: &Path) {
        for name in CONFIGS {
            self.read(&folder.join(name));
        }
    }

    fn walk(&mut self, folder: &Path, deep: usize, left: &mut usize) {
        self.read(&folder.join(MANIFEST));
        self.configured(&folder.join(".cargo"));
        if deep == 0 {
            return;
        }
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let plain = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if !plain || name.starts_with('.') || name == "target" || name == "node_modules" {
                continue;
            }
            if *left == 0 {
                (self.incremental, self.debug) = (true, true);
                return;
            }
            *left -= 1;
            self.walk(&entry.path(), deep - 1, left);
        }
    }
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
    if trees.is_empty() {
        return Vec::new();
    }
    let said = |name: &str| variables.iter().any(|(each, _)| each == name);
    let mut chosen = Chosen {
        incremental: SAID[..3].iter().any(|name| said(name)),
        debug: said(SAID[3]),
    };
    if let Some(own) = own(variables) {
        chosen.configured(&own);
    }
    let mut left = MOST;
    for tree in &trees {
        chosen.walk(Path::new(tree), DEEP, &mut left);
    }
    let given = NAMES.into_iter().zip(VALUES);
    let given = given.zip([chosen.incremental, chosen.debug]);
    let free = given.filter(|(_, chosen)| !chosen);
    free.map(|((name, value), _)| (name.to_string(), value.to_string()))
        .collect()
}

#[cfg(test)]
mod tests;

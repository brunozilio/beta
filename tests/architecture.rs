use std::fs;
use std::path::{Path, PathBuf};

const LAYERS: [(&str, &[&str]); 12] = [
    ("json", &[]),
    ("encoding", &[]),
    ("sys", &[]),
    ("toml", &["json"]),
    ("sdk", &["json"]),
    ("testkit", &["json", "sdk"]),
    ("runtime", &["json", "sdk", "testkit"]),
    ("guardrails", &["json", "sdk"]),
    (
        "harness",
        &["guardrails", "json", "runtime", "sdk", "testkit", "toml"],
    ),
    ("llm", &["encoding", "json", "sdk"]),
    ("local", &["sdk"]),
    ("ui", &["encoding", "json", "sdk", "sys"]),
];
const CORE: [&str; 8] = [
    "crates/sdk",
    "crates/runtime",
    "crates/guardrails",
    "crates/harness",
    "src/tools",
    "src/agents",
    "src/skills",
    "src/modes",
];
const MACHINE_MODULES: [&str; 4] = ["fs", "process", "net", "env"];
const MACHINE_CALLS: [&str; 3] = ["io::stdin", "io::stdout", "io::stderr"];
const UNSAFE_FILES: [&str; 1] = ["crates/ui/src/tty.rs"];
const UNSAFE_MARKS: [&str; 4] = ["unsafe {", "unsafe fn", "unsafe extern", "unsafe impl"];
const UNSAFE_ESCAPE: &str = "#![allow(unsafe_code)]";
const ESCAPES: [&str; 4] = ["#[allow(", "#![allow(", "#[expect(", "#![expect("];
const DEPENDENCY_TABLES: [&str; 3] = [
    "[dependencies]",
    "[dev-dependencies]",
    "[build-dependencies]",
];
const LINTS_OPT_IN: &str = "[lints]\nworkspace = true";
const TEST_MARK: &str = "#[cfg(test)]";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn relative(path: &Path) -> String {
    path.strip_prefix(root())
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

fn crate_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root().join("crates"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn manifests() -> Vec<PathBuf> {
    let mut found = vec![root().join("Cargo.toml")];
    found.extend(
        crate_names()
            .iter()
            .map(|name| root().join("crates").join(name).join("Cargo.toml")),
    );
    found
}

fn sources(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn all_sources() -> Vec<PathBuf> {
    let mut found = sources(&root().join("crates"));
    found.extend(sources(&root().join("src")));
    found
}

fn dependency_lines(manifest: &str) -> Vec<&str> {
    let mut inside = false;
    let mut lines = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = DEPENDENCY_TABLES.contains(&line);
        } else if inside && !line.is_empty() && !line.starts_with('#') {
            lines.push(line);
        }
    }
    lines
}

fn dependency_name(line: &str) -> &str {
    line.split('=').next().unwrap_or(line).trim()
}

fn production(source: &str) -> &str {
    source.split(TEST_MARK).next().unwrap_or(source)
}

fn grouped(compact: &str) -> Vec<String> {
    let mut modules = Vec::new();
    for group in compact.split("std::{").skip(1) {
        let mut depth = 0usize;
        let mut item = String::new();
        for c in group.chars() {
            match c {
                '}' if depth == 0 => break,
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => modules.push(std::mem::take(&mut item)),
                _ if depth == 0 => item.push(c),
                _ => {}
            }
        }
        modules.push(item);
    }
    modules
}

fn machine_uses(source: &str) -> Vec<String> {
    let compact: String = production(source)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let heads: Vec<String> = grouped(&compact)
        .iter()
        .map(|item| item.split("::").next().unwrap_or_default().to_string())
        .collect();
    let mut found: Vec<String> = MACHINE_MODULES
        .iter()
        .filter(|module| {
            let direct = format!("std::{module}");
            let named = compact.split(&direct).skip(1).any(|rest| !continues(rest));
            named || heads.iter().any(|head| head == *module)
        })
        .map(|module| format!("std::{module}"))
        .collect();
    found.extend(
        MACHINE_CALLS
            .iter()
            .filter(|call| compact.contains(*call))
            .map(|call| format!("std::{call}")),
    );
    found
}

fn continues(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

#[test]
fn every_crate_has_a_layer_and_depends_only_on_what_the_layer_allows() {
    let mut broken = Vec::new();
    for name in crate_names() {
        let Some((_, allowed)) = LAYERS.iter().find(|(layer, _)| *layer == name) else {
            broken.push(format!(
                "{name}: not in LAYERS. Add it with the crates it may use."
            ));
            continue;
        };
        let manifest = read(&root().join("crates").join(&name).join("Cargo.toml"));
        for line in dependency_lines(&manifest) {
            let dependency = dependency_name(line);
            if !allowed.contains(&dependency) {
                broken.push(format!(
                    "{name} depends on {dependency}; its layer allows {allowed:?}."
                ));
            }
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn every_dependency_is_a_crate_of_this_workspace() {
    let mut broken = Vec::new();
    for manifest in manifests() {
        let text = read(&manifest);
        for line in dependency_lines(&text) {
            if !line.contains("path =") {
                broken.push(format!("{}: {line}", relative(&manifest)));
            }
        }
    }
    let lock = read(&root().join("Cargo.lock"));
    broken.extend(
        lock.lines()
            .filter(|line| line.starts_with("source ="))
            .map(|line| format!("Cargo.lock: {line}")),
    );
    assert!(
        broken.is_empty(),
        "external crates are not allowed; write it in crates/:\n{}",
        broken.join("\n")
    );
}

#[test]
fn every_crate_follows_the_workspace_lints() {
    let missing: Vec<String> = manifests()
        .iter()
        .filter(|manifest| !read(manifest).contains(LINTS_OPT_IN))
        .map(|manifest| relative(manifest))
        .collect();
    assert!(
        missing.is_empty(),
        "add `[lints]` with `workspace = true` to: {missing:?}"
    );
}

#[test]
fn the_core_reaches_the_machine_only_through_ports() {
    let mut broken = Vec::new();
    for folder in CORE {
        for file in sources(&root().join(folder)) {
            for used in machine_uses(&read(&file)) {
                broken.push(format!("{} uses {used}", relative(&file)));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "take a port from sdk (Files, Shell, Front) instead:\n{}",
        broken.join("\n")
    );
}

#[test]
fn unsafe_code_lives_only_in_the_listed_files() {
    let broken: Vec<String> = all_sources()
        .iter()
        .filter(|file| !UNSAFE_FILES.contains(&relative(file).as_str()))
        .filter(|file| {
            let source = read(file);
            UNSAFE_MARKS.iter().any(|mark| source.contains(mark))
        })
        .map(|file| relative(file))
        .collect();
    assert!(
        broken.is_empty(),
        "unsafe is only allowed in {UNSAFE_FILES:?}; found it in {broken:?}"
    );
}

#[test]
fn no_lint_is_silenced_in_the_code() {
    let mut broken = Vec::new();
    for file in all_sources() {
        let name = relative(&file);
        let source = read(&file);
        let source = match UNSAFE_FILES.contains(&name.as_str()) {
            true => source.replacen(UNSAFE_ESCAPE, "", 1),
            false => source,
        };
        if ESCAPES.iter().any(|escape| source.contains(escape)) {
            broken.push(name);
        }
    }
    assert!(
        broken.is_empty(),
        "fix the code instead of silencing the lint in {broken:?}"
    );
}

#[test]
fn the_rules_see_the_code_they_guard() {
    assert!(crate_names().contains(&"ui".to_string()));
    assert!(all_sources().len() > 10);
    assert!(UNSAFE_FILES.iter().all(|file| root().join(file).is_file()));
}

#[test]
fn dependency_lines_come_only_from_dependency_tables() {
    let manifest = "[package]\nname = \"x\"\n\n[dependencies]\njson = { path = \"../json\" }\n# note\n\n[dev-dependencies]\nserde = \"1\"\n\n[lints]\nworkspace = true\n";
    let lines = dependency_lines(manifest);
    assert_eq!(
        lines,
        vec!["json = { path = \"../json\" }", "serde = \"1\""]
    );
    assert_eq!(dependency_name(lines[0]), "json");
}

#[test]
fn machine_uses_are_found_in_every_import_shape() {
    assert_eq!(machine_uses("use std::fs;"), vec!["std::fs"]);
    assert_eq!(
        machine_uses("use std::{\n    io::{self, Write},\n    process::Command,\n};"),
        vec!["std::process"]
    );
    assert_eq!(
        machine_uses("fn home() { std::env::var(\"HOME\"); }"),
        vec!["std::env"]
    );
    assert_eq!(
        machine_uses("let out = io::stdout();"),
        vec!["std::io::stdout"]
    );
}

#[test]
fn machine_uses_ignore_other_modules_and_test_code() {
    assert!(machine_uses("use std::fmt;\nuse std::{io::Write, sync::Arc};").is_empty());
    assert!(machine_uses("fn pure() {}\n#[cfg(test)]\nmod tests { use std::fs; }").is_empty());
}

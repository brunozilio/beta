use rules::comments::{hash_comment, rust_comment};
use rules::files::{entries, read, relative, sources, with_extension};
use rules::machine::machine_uses;
use rules::manifests::{LINTS_OPT_IN, dependency_lines, shared_dependency_lines};
use rules::placement::{FILE_LINES, holds_tests_inline, test_only};
use std::path::{Path, PathBuf};

const REPOSITORIES: [&str; 2] = [
    "https://github.com/brunozilio/beta",
    "https://github.com/brunozilio/beta-cli",
];
const EXTERNAL: [(&str, &str); 7] = [
    ("bitflags", "2.13.2"),
    ("errno", "0.3.15"),
    ("libc", "0.2.191"),
    ("linux-raw-sys", "0.12.1"),
    ("rustix", "1.1.6"),
    ("windows-link", "0.2.1"),
    ("windows-sys", "0.61.2"),
];
const EXTERNAL_SOURCE: &str = "source = \"registry+https://github.com/rust-lang/crates.io-index\"";
const EXTERNAL_USER: &str = "local";
const ESCAPES: [&str; 4] = ["#[allow(", "#![allow(", "#[expect(", "#![expect("];
const UNSAFE_MARKS: [&str; 4] = ["unsafe {", "unsafe fn", "unsafe extern", "unsafe impl"];
const PLAIN_FILES: [&str; 9] = [
    "Cargo.toml",
    "clippy.toml",
    "rustfmt.toml",
    "rust-toolchain.toml",
    "brand.toml",
    "plugin.toml",
    "Makefile",
    ".gitignore",
    ".cargo/config.toml",
];
const PLAIN_FOLDERS: [&str; 3] = [".githooks", ".github/workflows", "scripts"];
const PLUGIN_MANIFEST: &str = "plugin.toml";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn named(path: &Path) -> String {
    relative(&root(), path)
}

fn manifest() -> String {
    read(&root().join("Cargo.toml"))
}

fn code() -> Vec<PathBuf> {
    sources(&root().join("src"))
}

fn pinned(line: &str) -> Option<(&'static str, &str)> {
    let repository = REPOSITORIES
        .iter()
        .find(|each| line.contains(&format!("git = \"{each}\"")))?;
    let tag = line.split("tag = \"").nth(1)?.split('"').next()?;
    tag.starts_with('v').then_some((*repository, tag))
}

fn from_a_tag(source: &str, repositories: &[&str]) -> bool {
    let mut tagged = repositories.iter();
    tagged.any(|each| source.starts_with(&format!("source = \"git+{each}?tag=")))
}

fn locked_field<'a>(block: &'a str, key: &str) -> &'a str {
    let lines = block.lines();
    let mut found = lines.filter_map(|line| line.strip_prefix(key)?.strip_prefix(" = \""));
    found.next().map_or("", |value| value.trim_end_matches('"'))
}

fn locked_outside(lock: &str) -> Vec<String> {
    let mut broken = Vec::new();
    let mut through = false;
    let mut external = Vec::new();
    for block in lock.split("[[package]]").skip(1) {
        let Some(source) = block.lines().find(|line| line.starts_with("source =")) else {
            continue;
        };
        let package = (locked_field(block, "name"), locked_field(block, "version"));
        if from_a_tag(source, &REPOSITORIES) {
            through |= package.0 == EXTERNAL_USER && from_a_tag(source, &REPOSITORIES[1..]);
        } else if source == EXTERNAL_SOURCE && EXTERNAL.contains(&package) {
            external.push(package);
        } else {
            broken.push(format!("Cargo.lock: {} {}, {source}", package.0, package.1));
        }
    }
    if !through {
        let stray = external.into_iter();
        broken.extend(stray.map(|(name, version)| {
            format!("Cargo.lock: {name} {version} does not come through the terminal channel's {EXTERNAL_USER}")
        }));
    }
    broken
}

#[test]
fn every_dependency_is_a_crate_of_the_core_or_of_the_terminal_channel_pinned_by_one_tag_each() {
    let text = manifest();
    let mut broken = Vec::new();
    let mut tags: Vec<(&str, &str)> = Vec::new();
    for line in shared_dependency_lines(&text) {
        match pinned(line) {
            Some(found) if !tags.iter().any(|(repository, _)| *repository == found.0) => {
                tags.push(found)
            }
            Some(found) if tags.contains(&found) => {}
            Some((repository, tag)) => broken.push(format!(
                "{line}: {repository} is taken at another tag than {tag}"
            )),
            None => broken.push(format!(
                "{line}: not a crate of {REPOSITORIES:?} with a tag"
            )),
        }
    }
    let local = dependency_lines(&text).into_iter();
    let local = local.filter(|line| !line.contains("workspace = true"));
    broken.extend(local.map(|line| format!("{line}: take it from [workspace.dependencies]")));
    let lock = read(&root().join("Cargo.lock"));
    broken.extend(locked_outside(&lock));
    assert!(
        broken.is_empty(),
        "external crates are not allowed; take them from the core or the terminal channel by tag. The only ones the lock may hold are the packages of EXTERNAL at exactly those versions, the ones the terminal channel's {EXTERNAL_USER} brings: if the channel's tag changed them, copy its list (EXTERNAL in its tests/architecture.rs) here:\n{}",
        broken.join("\n")
    );
}

#[test]
fn a_locked_package_from_outside_passes_only_as_the_terminal_channel_lists_it() {
    let package = |name: &str, version: &str, source: &str| {
        format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}\n\n")
    };
    let core = format!("source = \"git+{}?tag=v1.0.0#0\"", REPOSITORIES[0]);
    let channel = format!("source = \"git+{}?tag=v2.0.0#0\"", REPOSITORIES[1]);
    let own = "[[package]]\nname = \"own\"\nversion = \"0.1.0\"\n\n";
    let mut brought = String::new();
    for (name, version) in EXTERNAL {
        brought.push_str(&package(name, version, EXTERNAL_SOURCE));
    }
    let without = package("sdk", "1.0.0", &core) + own;
    assert_eq!(locked_outside(&without), Vec::<String>::new());
    assert_eq!(locked_outside(&(without.clone() + &brought)).len(), 7);
    let core_named = without.clone() + &package(EXTERNAL_USER, "1.0.0", &core) + &brought;
    assert_eq!(locked_outside(&core_named).len(), 7);
    let with = without + &package(EXTERNAL_USER, "2.0.0", &channel) + &brought;
    assert_eq!(locked_outside(&with), Vec::<String>::new());
    let newer = with.replace("version = \"1.1.6\"", "version = \"1.1.7\"");
    assert_eq!(locked_outside(&newer).len(), 1);
    let more = with.clone() + &package("serde", "1.0.0", EXTERNAL_SOURCE);
    assert_eq!(locked_outside(&more).len(), 1);
    let branch = format!("source = \"git+{}?branch=main#0\"", REPOSITORIES[1]);
    assert_eq!(
        locked_outside(&(with + &package("ui", "2.0.0", &branch))).len(),
        1
    );
}

#[test]
fn the_package_follows_the_workspace_lints() {
    assert!(
        manifest().contains(LINTS_OPT_IN),
        "add `[lints]` with `workspace = true` to Cargo.toml"
    );
}

#[test]
fn the_plugin_package_program_and_manifest_share_one_name() {
    let name = env!("CARGO_PKG_NAME");
    let described = read(&root().join(PLUGIN_MANIFEST));
    let broken: Vec<&str> = ["name", "command"]
        .into_iter()
        .filter(|key| {
            !described
                .lines()
                .any(|line| line == format!("{key} = \"{name}\""))
        })
        .collect();
    assert!(
        broken.is_empty(),
        "{PLUGIN_MANIFEST}: {broken:?} must be {name}"
    );
    let manifest = plugin::manifest::read(&described);
    assert!(manifest.is_ok(), "{manifest:?}");
}

#[test]
fn the_provider_reaches_the_machine_only_through_ports() {
    let mut broken = Vec::new();
    for file in code().iter().filter(|file| !test_only(file)) {
        if file.ends_with("src/main.rs") {
            continue;
        }
        for used in machine_uses(&read(file)) {
            broken.push(format!("{} uses {used}", named(file)));
        }
    }
    assert!(
        broken.is_empty(),
        "a provider never does IO; use the ports in its Ctx:\n{}",
        broken.join("\n")
    );
}

fn plain_files() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = PLAIN_FILES.iter().map(|name| root().join(name)).collect();
    for folder in PLAIN_FOLDERS {
        found.extend(
            entries(&root().join(folder))
                .into_iter()
                .filter(|path| path.is_file()),
        );
    }
    found.extend(with_extension(&root().join(".github/actions"), "yml"));
    found.extend(with_extension(&root().join("src"), "toml"));
    found
}

#[test]
fn no_file_has_a_comment() {
    let mut broken = Vec::new();
    let mut rust = code();
    rust.extend(sources(&root().join("tests")));
    for file in rust {
        let line = rust_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    for file in plain_files() {
        let line = hash_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    assert!(
        broken.is_empty(),
        "remove the comment; explain in README.md or CLAUDE.md instead: {broken:?}"
    );
}

#[test]
fn no_lint_is_silenced_and_no_code_is_unsafe() {
    let mut all = code();
    all.extend(sources(&root().join("tests")));
    all.retain(|file| !file.ends_with(file!()));
    let broken: Vec<String> = all
        .iter()
        .filter(|file| {
            let source = read(file);
            let marks = ESCAPES.iter().chain(UNSAFE_MARKS.iter());
            marks.into_iter().any(|mark| source.contains(mark))
        })
        .map(|file| named(file))
        .collect();
    assert!(
        broken.is_empty(),
        "fix the code instead of silencing a lint or reaching for unsafe in {broken:?}"
    );
}

#[test]
fn tests_live_in_their_own_file_beside_the_code() {
    let inline: Vec<String> = code()
        .iter()
        .filter(|path| !test_only(path) && holds_tests_inline(&read(path)))
        .map(|path| named(path))
        .collect();
    assert!(
        inline.is_empty(),
        "move each `#[cfg(test)] mod tests {{ ... }}` to its own file, declared as `#[cfg(test)] mod tests;` (`foo.rs` takes `foo/tests.rs`): {inline:?}"
    );
}

#[test]
fn no_production_file_grows_past_the_line_limit() {
    let oversized: Vec<String> = code()
        .iter()
        .filter(|path| !test_only(path) && read(path).lines().count() > FILE_LINES)
        .map(|path| named(path))
        .collect();
    assert!(
        oversized.is_empty(),
        "split each file into modules of one responsibility, at most {FILE_LINES} lines each: {oversized:?}"
    );
}

#[test]
fn the_rules_see_the_code_they_guard() {
    assert!(code().len() > 3);
    assert!(plain_files().iter().all(|path| path.is_file()));
    assert!(read(&root().join("Cargo.lock")).contains("source = \"git+"));
}

#[test]
fn a_dependency_counts_only_when_it_names_a_known_repository_and_a_tag() {
    let core = "sdk = { git = \"https://github.com/brunozilio/beta\", tag = \"v1.0.0\" }";
    assert_eq!(pinned(core), Some((REPOSITORIES[0], "v1.0.0")));
    let channel = "plugin = { git = \"https://github.com/brunozilio/beta-cli\", tag = \"v2.0.0\" }";
    assert_eq!(pinned(channel), Some((REPOSITORIES[1], "v2.0.0")));
    let branch = "sdk = { git = \"https://github.com/brunozilio/beta\", branch = \"main\" }";
    assert_eq!(pinned(branch), None);
    assert_eq!(pinned("sdk = \"1\""), None);
    assert_eq!(
        pinned("x = { git = \"https://github.com/other/core\", tag = \"v1\" }"),
        None
    );
}

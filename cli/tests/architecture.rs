use rules::comments::{hash_comment, rust_comment};
use rules::files::{entries, packages_in, read, relative, sources, with_extension};
use rules::machine::machine_uses;
use rules::manifests::{LINTS_OPT_IN, dependency_lines, dependency_name, shared_dependency_lines};
use rules::placement::{FILE_LINES, holds_tests_inline, test_only};
use std::path::{Path, PathBuf};

const LAYERS: [(&str, &[&str]); 21] = [
    ("access", &[]),
    ("encoding", &[]),
    ("regex", &[]),
    ("signing", &[]),
    ("words", &[]),
    ("httpd", &[]),
    ("toml", &["json"]),
    ("toolbox", &["sys"]),
    ("ws", &["encoding"]),
    ("local", &["machine", "rustix", "sdk", "sys", "words"]),
    (
        "browser",
        &["encoding", "httpd", "json", "sdk", "sys", "toolbox", "ws"],
    ),
    (
        "remote",
        &["access", "encoding", "httpd", "json", "sdk", "sys", "ws"],
    ),
    ("scim", &["json"]),
    ("sso", &["access", "encoding", "json", "sdk"]),
    (
        "web",
        &[
            "access", "encoding", "httpd", "json", "scim", "sys", "words", "ws",
        ],
    ),
    (
        "plugin",
        &[
            "encoding", "json", "sdk", "signing", "sys", "testkit", "toml", "wire",
        ],
    ),
    (
        "ui",
        &["encoding", "json", "sdk", "sys", "toolbox", "words"],
    ),
    (
        "builtin",
        &[
            "encoding", "json", "regex", "rules", "sdk", "signing", "sys", "testkit", "toml",
            "toolbox", "ui", "words",
        ],
    ),
    (
        "commands",
        &[
            "builtin", "encoding", "harness", "json", "sdk", "sys", "testkit", "toolbox", "words",
        ],
    ),
    (
        "development-workflow",
        &[
            "builtin", "commands", "encoding", "json", "local", "plugin", "sdk", "signing",
            "testkit", "toolbox", "words",
        ],
    ),
    (
        "cli",
        &[
            "access",
            "browser",
            "builtin",
            "commands",
            "development-workflow",
            "encoding",
            "harness",
            "httpd",
            "json",
            "local",
            "machine",
            "plugin",
            "remote",
            "runtime",
            "scim",
            "sdk",
            "serve",
            "signing",
            "sso",
            "sys",
            "telemetry",
            "testkit",
            "toolbox",
            "ui",
            "web",
            "words",
            "wire",
        ],
    ),
];
const CORE_CRATES: [&str; 12] = [
    "harness",
    "json",
    "machine",
    "rules",
    "runtime",
    "sdk",
    "serve",
    "stdio",
    "sys",
    "telemetry",
    "testkit",
    "wire",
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
const EXTERNAL_NAMED: &str = "rustix";
const EXTERNAL_USER: &str = "crates/local/Cargo.toml";
const PLUGIN_START: &str = "src/main.rs";
const DOMAIN_RULES: [&str; 12] = [
    "native",
    "plugins",
    "src/ai_providers",
    "src/prompts",
    "src/store",
    "src/watches",
    "src/workflows",
    "src/hooks",
    "src/tools",
    "src/agents",
    "src/skills",
    "src/modes",
];
const UNSAFE_FILES: [&str; 1] = ["crates/ui/src/tty.rs"];
const UNSAFE_MARKS: [&str; 4] = ["unsafe {", "unsafe fn", "unsafe extern", "unsafe impl"];
const UNSAFE_ESCAPE: &str = "#![allow(unsafe_code)]";
const ESCAPES: [&str; 4] = ["#[allow(", "#![allow(", "#[expect(", "#![expect("];
const PROVIDERS: &str = "src/ai_providers";
const CRATES: &str = "crates";
const PLUGINS: &str = "plugins";
const NATIVE: &str = "native";
const DOMAIN: &str = "builtin";
const PLUGIN_MANIFEST: &str = "plugin.toml";
const PROVIDER_DEFAULTS: &str = "config.toml";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn named(path: &Path) -> String {
    relative(&root(), path)
}

fn packages() -> Vec<(String, PathBuf)> {
    let names = packages_in(&root().join(CRATES)).into_iter();
    let mut found: Vec<(String, PathBuf)> = names
        .map(|name| {
            let folder = root().join(CRATES).join(&name);
            (name, folder)
        })
        .collect();
    let native = packages_in(&root().join(NATIVE)).into_iter();
    found.extend(native.map(|name| {
        let folder = root().join(NATIVE).join(&name);
        (name, folder)
    }));
    found.push((DOMAIN.to_string(), root()));
    found
}

fn crate_names() -> Vec<String> {
    packages().into_iter().map(|(name, _)| name).collect()
}

fn manifests() -> Vec<PathBuf> {
    let mut found = vec![root().join("Cargo.toml")];
    for (name, folder) in packages() {
        if name != DOMAIN {
            found.push(folder.join("Cargo.toml"));
        }
    }
    let plugins = packages_in(&root().join(PLUGINS)).into_iter();
    found.extend(plugins.map(|name| root().join(PLUGINS).join(name).join("Cargo.toml")));
    found
}

fn all_sources() -> Vec<PathBuf> {
    let mut found = sources(&root().join(CRATES));
    found.extend(sources(&root().join("src")));
    found.extend(sources(&root().join(NATIVE)));
    found.extend(sources(&root().join(PLUGINS)));
    found
}

#[test]
fn every_crate_has_a_layer_and_depends_only_on_what_the_layer_allows() {
    let mut broken = Vec::new();
    for (name, folder) in packages() {
        let Some((_, allowed)) = LAYERS.iter().find(|(layer, _)| *layer == name) else {
            broken.push(format!(
                "{name}: not in LAYERS. Add it with the crates it may use."
            ));
            continue;
        };
        let manifest = read(&folder.join("Cargo.toml"));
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
fn a_plugin_uses_only_the_crates_and_nothing_else_uses_a_plugin() {
    let plugins = packages_in(&root().join(PLUGINS));
    let mut crates = crate_names();
    crates.extend(CORE_CRATES.iter().map(|name| name.to_string()));
    let mut broken = Vec::new();
    for name in &plugins {
        let described = read(&root().join(PLUGINS).join(name).join(PLUGIN_MANIFEST));
        for key in ["name", "command"] {
            if !described
                .lines()
                .any(|line| line == format!("{key} = \"{name}\""))
            {
                broken.push(format!(
                    "plugins/{name}/{PLUGIN_MANIFEST}: its {key} must be {name}"
                ));
            }
        }
        let manifest = read(&root().join(PLUGINS).join(name).join("Cargo.toml"));
        let used = dependency_lines(&manifest).into_iter().map(dependency_name);
        for dependency in used.filter(|each| !crates.iter().any(|known| known == each)) {
            broken.push(format!(
                "the plugin {name} depends on {dependency}, not a crate of crates/, of the core or {DOMAIN}"
            ));
        }
    }
    let others = manifests()
        .into_iter()
        .filter(|path| !path.starts_with(root().join(PLUGINS)));
    for manifest in others {
        let text = read(&manifest);
        let used = dependency_lines(&text).into_iter().map(dependency_name);
        for dependency in used.filter(|each| plugins.iter().any(|plugin| plugin == each)) {
            broken.push(format!(
                "{} depends on the plugin {dependency}",
                named(&manifest)
            ));
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

fn from_here_or_the_core(line: &str) -> bool {
    let core = CORE_CRATES.contains(&dependency_name(line));
    line.contains("path =") || core && line.contains("workspace = true")
}

fn listed(manifest: &str, line: &str) -> bool {
    let pinned = EXTERNAL
        .iter()
        .filter(|(name, _)| *name == EXTERNAL_NAMED)
        .any(|(name, version)| line.starts_with(&format!("{name} = {{ version = \"={version}\"")));
    manifest == EXTERNAL_USER && pinned
}

fn locked_field<'a>(block: &'a str, key: &str) -> &'a str {
    let lines = block.lines();
    let mut found = lines.filter_map(|line| line.strip_prefix(key)?.strip_prefix(" = \""));
    found.next().map_or("", |value| value.trim_end_matches('"'))
}

fn locked_outside(lock: &str) -> Vec<String> {
    let mut broken = Vec::new();
    let mut seen = Vec::new();
    for block in lock.split("[[package]]").skip(1) {
        let source = block.lines().find(|line| line.starts_with("source ="));
        let Some(source) = source else {
            continue;
        };
        let package = (locked_field(block, "name"), locked_field(block, "version"));
        if source != EXTERNAL_SOURCE || !EXTERNAL.contains(&package) {
            let (name, version) = package;
            broken.push(format!("Cargo.lock: {name} {version}, {source}"));
        }
        seen.push(package);
    }
    let gone = EXTERNAL.iter().filter(|package| !seen.contains(package));
    broken.extend(gone.map(|(name, version)| {
        format!("Cargo.lock no longer holds {name} {version}: take it out of EXTERNAL")
    }));
    broken
}

#[test]
fn every_dependency_is_a_crate_of_this_workspace_or_of_the_core_or_a_listed_external_one() {
    let mut broken = Vec::new();
    for manifest in manifests() {
        let text = read(&manifest);
        let name = named(&manifest);
        let lines = dependency_lines(&text).into_iter();
        let outside = lines.filter(|line| !from_here_or_the_core(line) && !listed(&name, line));
        broken.extend(outside.map(|line| format!("{name}: {line}")));
    }
    let shared = read(&rules::root().join("Cargo.toml"));
    let loose = shared_dependency_lines(&shared).into_iter();
    let loose = loose.filter(|line| !line.contains("path ="));
    broken.extend(loose.map(|line| format!("Cargo.toml: {line}")));
    broken.extend(locked_outside(&read(&rules::root().join("Cargo.lock"))));
    assert!(
        broken.is_empty(),
        "external crates are not allowed, except the packages of EXTERNAL in tests/architecture.rs at exactly those versions, which only {EXTERNAL_USER} may name ({EXTERNAL_NAMED}, pinned with `=`); write the code in a crate of this workspace, or put back the listed version with cargo update --precise; a new package or version needs the owner's decision, then EXTERNAL, the pin and CLAUDE.md change together:\n{}",
        broken.join("\n")
    );
}

#[test]
fn a_locked_package_from_outside_passes_only_as_listed() {
    let package = |name: &str, version: &str, source: &str| {
        format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}\n\n")
    };
    let mut lock = "[[package]]\nname = \"local\"\nversion = \"0.1.0\"\n\n".to_string();
    for (name, version) in EXTERNAL {
        lock.push_str(&package(name, version, EXTERNAL_SOURCE));
    }
    assert_eq!(locked_outside(&lock), Vec::<String>::new());
    let newer = lock.replace("version = \"1.1.6\"", "version = \"1.1.7\"");
    assert_eq!(locked_outside(&newer).len(), 2);
    let more = lock.clone() + &package("serde", "1.0.0", EXTERNAL_SOURCE);
    assert_eq!(locked_outside(&more).len(), 1);
    let elsewhere = "source = \"git+https://example.com/rustix#0\"";
    let moved = lock.replace(&package("rustix", "1.1.6", EXTERNAL_SOURCE), "")
        + &package("rustix", "1.1.6", elsewhere);
    assert_eq!(locked_outside(&moved).len(), 1);
    assert!(listed(
        EXTERNAL_USER,
        "rustix = { version = \"=1.1.6\", default-features = false }"
    ));
    assert!(!listed(EXTERNAL_USER, "rustix = { version = \"1.1.6\" }"));
    assert!(!listed(EXTERNAL_USER, "libc = { version = \"=0.2.191\" }"));
    assert!(!listed(
        "crates/ui/Cargo.toml",
        "rustix = { version = \"=1.1.6\" }"
    ));
}

#[test]
fn every_crate_follows_the_workspace_lints() {
    let mut checked = manifests();
    checked.remove(0);
    checked.push(root().join("Cargo.toml"));
    let missing: Vec<String> = checked
        .iter()
        .filter(|manifest| !read(manifest).contains(LINTS_OPT_IN))
        .map(|manifest| named(manifest))
        .collect();
    assert!(
        missing.is_empty(),
        "add `[lints]` with `workspace = true` to: {missing:?}"
    );
}

fn starts_a_plugin(path: &Path) -> bool {
    path.starts_with(root().join(PLUGINS)) && path.ends_with(PLUGIN_START)
}

#[test]
fn the_domain_reaches_the_machine_only_through_ports() {
    let mut broken = Vec::new();
    for folder in DOMAIN_RULES {
        for file in sources(&root().join(folder)) {
            if test_only(&file) || starts_a_plugin(&file) {
                continue;
            }
            for used in machine_uses(&read(&file)) {
                broken.push(format!("{} uses {used}", named(&file)));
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
        .filter(|file| !UNSAFE_FILES.contains(&named(file).as_str()))
        .filter(|file| {
            let source = read(file);
            UNSAFE_MARKS.iter().any(|mark| source.contains(mark))
        })
        .map(|file| named(file))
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
        let name = named(&file);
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

fn plain_files() -> Vec<PathBuf> {
    let mut found = manifests();
    let providers = entries(&root().join(PROVIDERS)).into_iter();
    let defaults = providers.map(|folder| folder.join(PROVIDER_DEFAULTS));
    found.extend(defaults.filter(|path| path.is_file()));
    found.extend(with_extension(&root().join(PLUGINS), "toml"));
    found
}

#[test]
fn no_file_has_a_comment() {
    let mut broken = Vec::new();
    let mut rust = all_sources();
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
fn tests_live_in_their_own_file_beside_the_code() {
    let inline: Vec<String> = all_sources()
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
    let oversized: Vec<String> = all_sources()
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
    assert!(crate_names().contains(&"ui".to_string()));
    assert!(!packages_in(&root().join(PLUGINS)).is_empty());
    assert!(all_sources().len() > 10);
    assert!(UNSAFE_FILES.iter().all(|file| root().join(file).is_file()));
    assert!(
        DOMAIN_RULES
            .iter()
            .all(|folder| root().join(folder).is_dir())
    );
}

#[test]
fn a_dependency_counts_as_the_core_only_when_the_workspace_shares_it() {
    assert!(from_here_or_the_core("ui = { path = \"crates/ui\" }"));
    assert!(from_here_or_the_core("sdk = { workspace = true }"));
    assert!(!from_here_or_the_core("serde = { workspace = true }"));
    assert!(!from_here_or_the_core(
        "sdk = { git = \"https://example.com/sdk\", tag = \"v1.0.0\" }"
    ));
    assert!(!from_here_or_the_core("sdk = \"1\""));
}

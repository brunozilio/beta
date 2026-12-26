use rules::comments::{hash_comment, rust_comment, script_comment};
use rules::files::{entries, packages_in, read, relative, sources, with_extension};
use rules::machine::{machine_uses, port_calls};
use rules::manifests::{LINTS_OPT_IN, dependency_lines, dependency_name};
use rules::placement::{FILE_LINES, holds_tests_inline, test_only};
use rules::root;
use std::path::PathBuf;

const LAYERS: [(&str, &[&str]); 15] = [
    ("encoding", &[]),
    ("json", &[]),
    ("sys", &[]),
    ("rules", &[]),
    ("sdk", &["json"]),
    ("toml", &["json"]),
    (
        "providers",
        &["encoding", "json", "sdk", "sys", "testkit", "toml"],
    ),
    ("testkit", &["json", "sdk"]),
    ("runtime", &["json", "sdk", "testkit"]),
    ("harness", &["json", "runtime", "sdk", "sys", "testkit"]),
    ("telemetry", &["json", "sdk", "sys", "testkit"]),
    ("wire", &["json", "sdk", "testkit"]),
    (
        "serve",
        &[
            "harness",
            "json",
            "runtime",
            "sdk",
            "telemetry",
            "testkit",
            "wire",
        ],
    ),
    ("machine", &["sdk", "sys"]),
    ("stdio", &["json", "machine", "sdk", "serve", "sys"]),
];
const CORE: [&str; 7] = [
    "core/crates/providers",
    "core/crates/sdk",
    "core/crates/runtime",
    "core/crates/harness",
    "core/crates/telemetry",
    "core/crates/wire",
    "core/crates/serve",
];
const MECHANISM: [&str; 2] = ["core/crates/harness", "core/crates/runtime"];
const FOLDERS: [&str; 2] = ["core/crates", "engine"];
const RULES: &str = "core/crates/rules/tests";
const UNSAFE_MARKS: [&str; 4] = ["unsafe {", "unsafe fn", "unsafe extern", "unsafe impl"];
const ESCAPES: [&str; 4] = ["#[allow(", "#![allow(", "#[expect(", "#![expect("];
const PLAIN_FILES: [&str; 7] = [
    "Cargo.toml",
    "clippy.toml",
    "rustfmt.toml",
    "rust-toolchain.toml",
    "Makefile",
    ".gitignore",
    ".cargo/config.toml",
];
const SHARED: usize = 65_000;
const AREA: usize = 75_000;
const PLAIN_FOLDERS: [&str; 4] = [".githooks", ".claude/hooks", ".github/workflows", "scripts"];
const SCRIPT_FOLDERS: [&str; 4] = [
    "sdk/typescript/src",
    "sdk/typescript/test",
    "sdk/typescript/example",
    "sdk/typescript/scripts",
];
const DOCUMENTED: [&str; 2] = ["sdk/typescript/src/types", "sdk/typescript/src/flow/types"];

fn crate_folders() -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        let names = packages_in(&root().join(folder));
        found.extend(names.into_iter().map(|name| {
            let path = root().join(folder).join(&name);
            (name, path)
        }));
    }
    found
}

fn manifests() -> Vec<PathBuf> {
    let mut found = vec![root().join("Cargo.toml")];
    found.extend(
        crate_folders()
            .into_iter()
            .map(|(_, folder)| folder.join("Cargo.toml")),
    );
    found
}

fn all_sources() -> Vec<PathBuf> {
    let found = FOLDERS.iter().map(|folder| sources(&root().join(folder)));
    found.flatten().collect()
}

fn quoting_the_rules(path: &std::path::Path) -> bool {
    path.starts_with(root().join(RULES))
}

fn named(path: &std::path::Path) -> String {
    relative(&root(), path)
}

#[test]
fn every_crate_has_a_layer_and_depends_only_on_what_the_layer_allows() {
    let mut broken = Vec::new();
    for (name, folder) in crate_folders() {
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
fn every_dependency_is_a_crate_of_this_workspace() {
    let mut broken = Vec::new();
    for manifest in manifests() {
        let text = read(&manifest);
        for line in dependency_lines(&text) {
            if !line.contains("path =") {
                broken.push(format!("{}: {line}", named(&manifest)));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "external crates are not allowed in the core; write it in core/crates/ (cli/tests/architecture.rs guards Cargo.lock):\n{}",
        broken.join("\n")
    );
}

#[test]
fn every_crate_follows_the_workspace_lints() {
    let missing: Vec<String> = manifests()
        .iter()
        .skip(1)
        .filter(|manifest| !read(manifest).contains(LINTS_OPT_IN))
        .map(|manifest| named(manifest))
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
            if test_only(&file) {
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
fn the_mechanism_never_calls_the_ports_it_lends_to_tools_and_providers() {
    let mut broken = Vec::new();
    for folder in MECHANISM {
        for file in sources(&root().join(folder)) {
            if test_only(&file) {
                continue;
            }
            for called in port_calls(&read(&file)) {
                broken.push(format!("{} calls {called}", named(&file)));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "the core only lends these ports; call them from a tool, a hook or the channel:\n{}",
        broken.join("\n")
    );
}

#[test]
fn the_core_holds_no_unsafe_code() {
    let broken: Vec<String> = all_sources()
        .iter()
        .filter(|file| !quoting_the_rules(file))
        .filter(|file| {
            let source = read(file);
            UNSAFE_MARKS.iter().any(|mark| source.contains(mark))
        })
        .map(|file| named(file))
        .collect();
    assert!(
        broken.is_empty(),
        "unsafe belongs to a channel's terminal adapter, never the core; found it in {broken:?}"
    );
}

#[test]
fn no_lint_is_silenced_in_the_code() {
    let broken: Vec<String> = all_sources()
        .iter()
        .filter(|file| !quoting_the_rules(file))
        .filter(|file| {
            let source = read(file);
            ESCAPES.iter().any(|escape| source.contains(escape))
        })
        .map(|file| named(file))
        .collect();
    assert!(
        broken.is_empty(),
        "fix the code instead of silencing the lint in {broken:?}"
    );
}

fn plain_files() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = PLAIN_FILES.iter().map(|name| root().join(name)).collect();
    found.extend(manifests().into_iter().skip(1));
    for folder in PLAIN_FOLDERS {
        found.extend(entries(&root().join(folder)));
    }
    found
}

fn scripts() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in SCRIPT_FOLDERS {
        found.extend(with_extension(&root().join(folder), "ts"));
        found.extend(with_extension(&root().join(folder), "js"));
    }
    found
}

fn documented(path: &std::path::Path) -> bool {
    DOCUMENTED
        .iter()
        .any(|folder| path.starts_with(root().join(folder)))
}

#[test]
fn no_file_has_a_comment() {
    let mut broken = Vec::new();
    for file in all_sources() {
        let line = rust_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    for file in plain_files() {
        let line = hash_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    for file in scripts() {
        let line = script_comment(&read(&file), documented(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    assert!(
        broken.is_empty(),
        "remove the comment; explain in README.md or CLAUDE.md instead, or in a /** */ block of {DOCUMENTED:?}: {broken:?}"
    );
}

#[test]
fn only_the_typescript_types_may_carry_doc_blocks() {
    let types = root().join(DOCUMENTED[0]).join("hooks.ts");
    let flows = root().join(DOCUMENTED[1]).join("hooks.ts");
    let elsewhere = root().join("sdk/typescript/src/session.ts");
    assert!(documented(&types) && documented(&flows));
    assert!(!documented(&elsewhere));
    assert!(scripts().contains(&types) && scripts().contains(&elsewhere));
    assert_eq!(
        script_comment("/** Doc. */\nlet a;\n", documented(&types)),
        None
    );
    assert_eq!(
        script_comment("/** Doc. */\nlet a;\n", documented(&elsewhere)),
        Some(1)
    );
    assert_eq!(
        script_comment("let a; // note\n", documented(&types)),
        Some(1)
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
fn the_instructions_stay_short_enough_to_be_read_whole() {
    let mut files = vec![root().join("CLAUDE.md"), root().join("cli/CLAUDE.md")];
    let own = files.len();
    files.extend(entries(&root().join("cli/docs")));
    assert!(files.len() > own + 10);
    let index = read(&root().join("cli/CLAUDE.md"));
    for (at, file) in files.iter().enumerate() {
        let most = if at < own { SHARED } else { AREA };
        let size = read(file).len();
        assert!(
            size <= most,
            "{} has {size} bytes, past {most}: move a part of it to a file of cli/docs/ and name it in cli/CLAUDE.md",
            named(file)
        );
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            at < own || index.contains(&format!("`docs/{name}`")),
            "{name} is not in the table of cli/CLAUDE.md"
        );
    }
}

#[test]
fn the_rules_see_the_code_they_guard() {
    let names: Vec<String> = crate_folders().into_iter().map(|(name, _)| name).collect();
    assert!(names.contains(&"harness".to_string()));
    assert!(names.contains(&"stdio".to_string()));
    assert!(all_sources().len() > 10);
    assert!(CORE.iter().all(|folder| root().join(folder).is_dir()));
}

use std::fs;
use std::path::{Path, PathBuf};

const LAYERS: [(&str, &[&str]); 23] = [
    ("json", &[]),
    ("encoding", &[]),
    ("regex", &[]),
    ("sys", &[]),
    ("toml", &["json"]),
    ("sdk", &["json"]),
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
    ("local", &["machine", "sdk", "sys"]),
    ("ws", &["encoding"]),
    ("httpd", &[]),
    (
        "browser",
        &["encoding", "httpd", "json", "sdk", "sys", "ws"],
    ),
    ("remote", &["httpd", "json", "sdk", "sys", "ws"]),
    (
        "plugin",
        &["encoding", "json", "sdk", "sys", "testkit", "toml", "wire"],
    ),
    ("ui", &["encoding", "json", "sdk", "sys"]),
    (
        "commands",
        &[
            "builtin", "encoding", "harness", "json", "sdk", "sys", "testkit",
        ],
    ),
    (
        "cli",
        &[
            "browser",
            "builtin",
            "commands",
            "encoding",
            "harness",
            "json",
            "local",
            "plugin",
            "remote",
            "runtime",
            "sdk",
            "sys",
            "telemetry",
            "testkit",
            "ui",
        ],
    ),
];
const CORE: [&str; 15] = [
    "channels/cli/src/ai_providers",
    "channels/cli/src/prompts",
    "channels/cli/src/store",
    "crates/telemetry",
    "channels/cli/src/watches",
    "crates/sdk",
    "crates/runtime",
    "crates/wire",
    "crates/serve",
    "channels/cli/src/hooks",
    "crates/harness",
    "channels/cli/src/tools",
    "channels/cli/src/agents",
    "channels/cli/src/skills",
    "channels/cli/src/modes",
];
const MACHINE_MODULES: [&str; 4] = ["fs", "process", "net", "env"];
const MECHANISM: [&str; 2] = ["crates/harness", "crates/runtime"];
const LENT_PORTS: [&str; 7] = [
    "files", "shell", "vault", "env", "browser", "callback", "launcher",
];
const LENT_TRAITS: [&str; 6] = [
    "Files::",
    "Shell::",
    "Vault::",
    "Environment::",
    "Browser::",
    "Callback::",
];
const MACHINE_CALLS: [&str; 3] = ["io::stdin", "io::stdout", "io::stderr"];
const UNSAFE_FILES: [&str; 1] = ["channels/cli/crates/ui/src/tty.rs"];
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
const PLAIN_FILES: [&str; 6] = [
    "Cargo.toml",
    "clippy.toml",
    "rustfmt.toml",
    "rust-toolchain.toml",
    "Makefile",
    ".gitignore",
];
const PLAIN_FOLDERS: [&str; 4] = [".githooks", ".claude/hooks", ".github/workflows", "scripts"];
const PROVIDERS: &str = "channels/cli/src/ai_providers";
const CRATES: &str = "crates";
const CHANNEL: &str = "channels/cli";
const CHANNEL_CRATES: &str = "channels/cli/crates";
const ENGINE: &str = "engine";
const CHANNELS: &str = "channels";
const PLUGINS: &str = "channels/cli/plugins";
const DOMAIN: &str = "builtin";
const PLUGIN_MANIFEST: &str = "plugin.toml";
const PROVIDER_DEFAULTS: &str = "config.toml";

const FILE_LINES: usize = 300;
const TEST_ONLY_FILES: [&str; 2] = ["tests.rs", "testing.rs"];
const TEST_ONLY_SUFFIX: &str = "_tests.rs";
const TEST_ONLY_FOLDER: &str = "crates/testkit/";
const TEST_ONLY_MODULE: &str = "tests";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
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

fn names_in(folder: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root().join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn crate_names() -> Vec<String> {
    let mut names = names_in(CRATES);
    names.extend(names_in(ENGINE));
    names.extend(names_in(CHANNEL_CRATES));
    names
}

fn crate_folder(name: &str) -> PathBuf {
    let found = [CRATES, ENGINE].map(|folder| root().join(folder).join(name));
    let found = found.into_iter().find(|folder| folder.is_dir());
    found.unwrap_or_else(|| root().join(CHANNEL_CRATES).join(name))
}

fn manifests() -> Vec<PathBuf> {
    let mut found = vec![
        root().join("Cargo.toml"),
        root().join(CHANNEL).join("Cargo.toml"),
    ];
    for folder in [CRATES, ENGINE, CHANNEL_CRATES, PLUGINS] {
        let names = names_in(folder);
        found.extend(
            names
                .iter()
                .map(|name| root().join(folder).join(name).join("Cargo.toml")),
        );
    }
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
    let mut found = sources(&root().join(CRATES));
    found.extend(sources(&root().join(ENGINE)));
    found.extend(sources(&root().join(CHANNEL_CRATES)));
    found.extend(sources(&root().join(CHANNEL).join("src")));
    found.extend(sources(&root().join(PLUGINS)));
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

fn opens_a_module(item: &str) -> bool {
    let item = item.trim();
    let named = item
        .strip_prefix("pub(crate) ")
        .or_else(|| item.strip_prefix("pub "))
        .unwrap_or(item);
    named.starts_with("mod ") && named.contains('{')
}

fn holds_tests_inline(source: &str) -> bool {
    source.match_indices(TEST_MARK).any(|(start, _)| {
        let item = source[start + TEST_MARK.len()..]
            .trim_start()
            .lines()
            .next()
            .unwrap_or("");
        opens_a_module(item)
    })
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
    let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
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
        let manifest = read(&crate_folder(&name).join("Cargo.toml"));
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
fn the_core_depends_on_nothing_of_a_channel() {
    let core = names_in(CRATES);
    let mut broken = Vec::new();
    for name in &core {
        let manifest = read(&root().join(CRATES).join(name).join("Cargo.toml"));
        let used = dependency_lines(&manifest).into_iter().map(dependency_name);
        for dependency in used.filter(|each| !core.iter().any(|known| known == each)) {
            broken.push(format!(
                "the core crate {name} depends on {dependency}, which is not in {CRATES}/; move what it needs into the core or leave it to the channel"
            ));
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn nothing_outside_the_channels_depends_on_a_channel() {
    let mut broken = Vec::new();
    for folder in [CRATES, ENGINE] {
        for name in names_in(folder) {
            let manifest = read(&root().join(folder).join(&name).join("Cargo.toml"));
            for line in dependency_lines(&manifest) {
                if line.contains(&format!("{CHANNELS}/")) {
                    broken.push(format!(
                        "{folder}/{name} depends on {line}, which lives under {CHANNELS}/; the core and the engine must build without any channel"
                    ));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn a_plugin_uses_only_the_crates_and_nothing_else_uses_a_plugin() {
    let plugins = names_in(PLUGINS);
    let mut crates = crate_names();
    crates.push(DOMAIN.to_string());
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
                "the plugin {name} depends on {dependency}, not a crate of crates/ or {DOMAIN}"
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
                relative(&manifest)
            ));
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
        .skip(1)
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
            if test_only(&file) {
                continue;
            }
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

fn port_calls(source: &str) -> Vec<String> {
    let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
    let mut found: Vec<String> = LENT_TRAITS
        .iter()
        .filter(|name| compact.contains(*name))
        .map(|name| name.to_string())
        .collect();
    for port in LENT_PORTS {
        let mark = format!("{port}.");
        let called = compact.match_indices(&mark).any(|(at, _)| {
            let before = compact[..at].chars().last();
            let after = &compact[at + mark.len()..];
            let method: String = after
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                && !method.is_empty()
                && after[method.len()..].starts_with('(')
        });
        if called {
            found.push(format!("{port}.<call>"));
        }
    }
    found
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
                broken.push(format!("{} calls {called}", relative(&file)));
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

fn quoted(rest: &[char]) -> usize {
    let mut at = 1;
    while let Some(letter) = rest.get(at) {
        match letter {
            '\\' => at += 2,
            '"' => return at + 1,
            _ => at += 1,
        }
    }
    rest.len()
}

fn raw(rest: &[char]) -> usize {
    let hashes = rest.iter().skip(1).take_while(|letter| **letter == '#');
    let hashes = hashes.count();
    if rest.get(1 + hashes) != Some(&'"') {
        return 1;
    }
    let closes = |at: &usize| {
        let tail = rest.get(at + 1..at + 1 + hashes).unwrap_or_default();
        rest[*at] == '"' && tail.len() == hashes && tail.iter().all(|letter| *letter == '#')
    };
    let end = (2 + hashes..rest.len()).find(closes);
    end.map_or(rest.len(), |at| at + 1 + hashes)
}

fn escaped(rest: &[char]) -> usize {
    let end = (3..rest.len()).find(|at| rest[*at] == '\'');
    end.map_or(rest.len(), |at| at + 1)
}

fn rust_comment(source: &str) -> Option<usize> {
    let text: Vec<char> = source.chars().collect();
    let (mut at, mut line) = (0, 1);
    while at < text.len() {
        let rest = &text[at..];
        let skip = match rest {
            ['/', '/' | '*', ..] => return Some(line),
            ['"', ..] => quoted(rest),
            ['r', '"' | '#', ..] => raw(rest),
            ['\'', '\\', ..] => escaped(rest),
            ['\'', _, '\'', ..] => 3,
            _ => 1,
        };
        let passed = rest.iter().take(skip);
        line += passed.filter(|letter| **letter == '\n').count();
        at += skip;
    }
    None
}

fn hash_comment(text: &str) -> Option<usize> {
    let commented = |line: &str| {
        let mut quote = None;
        for letter in line.chars() {
            match (quote, letter) {
                (None, '#') => return true,
                (None, '"' | '\'') => quote = Some(letter),
                (Some(open), _) if open == letter => quote = None,
                _ => {}
            }
        }
        false
    };
    let lines = text.lines().enumerate();
    let mut lines = lines.filter(|(at, line)| !(*at == 0 && line.starts_with("#!")));
    lines
        .find(|(_, line)| commented(line))
        .map(|(at, _)| at + 1)
}

fn plain_files() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = PLAIN_FILES.iter().map(|name| root().join(name)).collect();
    found.extend(manifests().into_iter().skip(2));
    let plugins = names_in(PLUGINS).into_iter();
    found.extend(plugins.map(|name| root().join(PLUGINS).join(name).join(PLUGIN_MANIFEST)));
    for folder in PLAIN_FOLDERS {
        let entries = fs::read_dir(root().join(folder)).into_iter().flatten();
        found.extend(entries.flatten().map(|entry| entry.path()));
    }
    let providers = fs::read_dir(root().join(PROVIDERS)).into_iter().flatten();
    let defaults = providers
        .flatten()
        .map(|entry| entry.path().join(PROVIDER_DEFAULTS));
    found.extend(defaults.filter(|path| path.is_file()));
    found
}

#[test]
fn no_file_has_a_comment() {
    let mut broken = Vec::new();
    let mut rust = all_sources();
    rust.extend(sources(&root().join(CHANNEL).join("tests")));
    for file in rust {
        let line = rust_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", relative(&file))));
    }
    for file in plain_files() {
        let line = hash_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", relative(&file))));
    }
    assert!(
        broken.is_empty(),
        "remove the comment; explain in README.md or CLAUDE.md instead: {broken:?}"
    );
}

#[test]
fn comments_are_found_and_text_that_looks_like_one_is_not() {
    assert_eq!(rust_comment("fn a() {}\n// note\n"), Some(2));
    assert_eq!(rust_comment("fn a() {} /* note */"), Some(1));
    assert_eq!(rust_comment("let x = 1; /// doc"), Some(1));
    let fine = "let a = \"https://x.test\";\nlet b = r#\"// \" /* \"#;\nlet c = ('/', '\\'', '\"');\nfn d<'a>(e: &'a str) -> u8 { 4 / 2 }\n";
    assert_eq!(rust_comment(fine), None);
    assert_eq!(hash_comment("#!/bin/sh\necho \"# no\" '#'\n"), None);
    assert_eq!(hash_comment("a = 1\nb = 2 # note\n"), Some(2));
    assert_eq!(hash_comment("a = 1\n#!/bin/sh\n"), Some(2));
}

fn test_only(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    name.is_some_and(|name| {
        TEST_ONLY_FILES.contains(&name.as_str()) || name.ends_with(TEST_ONLY_SUFFIX)
    }) || relative(path).starts_with(TEST_ONLY_FOLDER)
        || path.parent().is_some_and(|folder| {
            folder
                .components()
                .any(|part| part.as_os_str() == TEST_ONLY_MODULE)
        })
}

fn production_lines(path: &Path) -> usize {
    read(path).lines().count()
}

#[test]
fn tests_live_in_their_own_file_beside_the_code() {
    let inline: Vec<String> = all_sources()
        .iter()
        .filter(|path| !test_only(path) && holds_tests_inline(&read(path)))
        .map(|path| relative(path))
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
        .filter(|path| !test_only(path) && production_lines(path) > FILE_LINES)
        .map(|path| relative(path))
        .collect();
    assert!(
        oversized.is_empty(),
        "split each file into modules of one responsibility, at most {FILE_LINES} lines each: {oversized:?}"
    );
}

#[test]
fn the_rules_see_the_code_they_guard() {
    assert!(crate_names().contains(&"ui".to_string()));
    assert!(names_in(PLUGINS).len() > 1);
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
fn machine_uses_ignore_other_modules() {
    assert!(machine_uses("use std::fmt;\nuse std::{io::Write, sync::Arc};").is_empty());
}

#[test]
fn a_test_module_written_inline_is_found_and_one_declared_apart_is_not() {
    assert!(holds_tests_inline(
        "fn a() {}\n#[cfg(test)]\nmod tests {\n}\n"
    ));
    assert!(holds_tests_inline(
        "#[cfg(test)]\npub(crate) mod testing {\n}\n"
    ));
    assert!(!holds_tests_inline("fn a() {}\n#[cfg(test)]\nmod tests;\n"));
    assert!(!holds_tests_inline("#[cfg(test)]\nfn helper() {}\n"));
}

#[test]
fn test_files_are_told_apart_from_the_code() {
    assert!(test_only(Path::new("src/store/foo/tests.rs")));
    assert!(test_only(Path::new("src/prompt/background_tests.rs")));
    assert!(!test_only(Path::new("src/store/foo.rs")));
}

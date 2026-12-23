use rules::comments::{hash_comment, rust_comment};
use rules::files::{packages_in, read, relative, sources, with_extension};
use rules::manifests::{LINTS_OPT_IN, dependency_lines, dependency_name};
use rules::placement::{FILE_LINES, holds_tests_inline, test_only};
use rules::root;
use std::path::{Path, PathBuf};

const FOLDER: &str = "local";
const LAYERS: [(&str, &[&str]); 3] = [
    ("apple", &[]),
    ("speech", &["apple", "json"]),
    ("think", &["apple", "json"]),
];
const UNSAFE_FILES: [&str; 5] = [
    "local/apple/src/audio/queue.rs",
    "local/apple/src/audio/unit.rs",
    "local/apple/src/gpu/metal.rs",
    "local/apple/src/objc.rs",
    "local/apple/src/quartz.rs",
];
const UNSAFE_MARKS: [&str; 5] = [
    "unsafe {",
    "unsafe fn",
    "unsafe extern",
    "unsafe impl",
    "unsafe_code",
];
const UNSAFE_ESCAPE: &str = "#![allow(unsafe_code)]";
const ESCAPES: [&str; 4] = ["#[allow(", "#![allow(", "#[expect(", "#![expect("];

fn named(path: &Path) -> String {
    relative(&root(), path)
}

fn rust() -> Vec<PathBuf> {
    sources(&root().join(FOLDER))
}

fn kernels() -> Vec<PathBuf> {
    with_extension(&root().join(FOLDER), "metal")
}

fn manifests() -> Vec<(String, PathBuf)> {
    let folder = root().join(FOLDER);
    let names = packages_in(&folder).into_iter();
    names
        .map(|name| (name.clone(), folder.join(name).join("Cargo.toml")))
        .collect()
}

#[test]
fn every_crate_uses_only_the_crates_of_its_layer() {
    let mut broken = Vec::new();
    for (name, manifest) in manifests() {
        let Some((_, allowed)) = LAYERS.iter().find(|(layer, _)| *layer == name) else {
            broken.push(format!("{name}: not in LAYERS"));
            continue;
        };
        let text = read(&manifest);
        if !text.contains(LINTS_OPT_IN) {
            broken.push(format!("{name}: add `[lints]` with `workspace = true`"));
        }
        for line in dependency_lines(&text) {
            let known = allowed.contains(&dependency_name(line));
            if !known || !line.contains("workspace = true") {
                broken.push(format!("{name}: {line}; its layer allows {allowed:?}"));
            }
        }
    }
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn unsafe_code_lives_only_in_the_files_that_call_the_system() {
    let mut broken = Vec::new();
    for file in rust() {
        let (name, source) = (named(&file), read(&file));
        let listed = UNSAFE_FILES.contains(&name.as_str());
        let source = match listed {
            true => source.replacen(UNSAFE_ESCAPE, "", 1),
            false => source,
        };
        let marked = UNSAFE_MARKS.iter().any(|mark| source.contains(mark));
        if marked && !listed || ESCAPES.iter().any(|escape| source.contains(escape)) {
            broken.push(name);
        }
    }
    assert!(
        broken.is_empty(),
        "unsafe is only allowed in {UNSAFE_FILES:?}, and no other lint is silenced; found it in {broken:?}"
    );
}

#[test]
fn no_file_has_a_comment() {
    let mut broken = Vec::new();
    for file in rust().into_iter().chain(kernels()) {
        let line = rust_comment(&read(&file));
        broken.extend(line.map(|line| format!("{}:{line}", named(&file))));
    }
    for (name, manifest) in manifests() {
        let line = hash_comment(&read(&manifest));
        broken.extend(line.map(|line| format!("{name}/Cargo.toml:{line}")));
    }
    assert!(
        broken.is_empty(),
        "remove the comment; explain in local/README.md instead: {broken:?}"
    );
}

#[test]
fn files_are_short_and_keep_their_tests_apart() {
    let mut broken = Vec::new();
    for file in rust().into_iter().chain(kernels()) {
        let source = read(&file);
        if test_only(&file) {
            continue;
        }
        if source.lines().count() > FILE_LINES || holds_tests_inline(&source) {
            broken.push(named(&file));
        }
    }
    assert!(
        broken.is_empty(),
        "at most {FILE_LINES} lines each, with the tests in their own file: {broken:?}"
    );
}

#[test]
fn the_rules_see_the_code_they_guard() {
    assert_eq!(manifests().len(), LAYERS.len());
    assert!(rust().len() > 10 && kernels().len() > 3);
    assert!(UNSAFE_FILES.iter().all(|file| root().join(file).is_file()));
}

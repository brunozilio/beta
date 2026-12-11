use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const INTERFACE: [&str; 4] = [
    "crates/ui/src",
    "crates/commands/src",
    "crates/cli/src",
    "src/modes",
];
const CALLS: [&str; 2] = ["tr!(", "drawn!("];
const TEST_MARK: &str = "#[cfg(test)]\nmod tests";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
    found
}

fn production(source: &str) -> &str {
    source.find(TEST_MARK).map_or(source, |at| &source[..at])
}

fn literal(rest: &str) -> Option<String> {
    let mut chars = rest.trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    while let Some(each) = chars.next() {
        match each {
            '"' => return Some(out),
            '\\' => escaped(&mut chars, &mut out)?,
            other => out.push(other),
        }
    }
    None
}

fn escaped(chars: &mut std::str::Chars, out: &mut String) -> Option<()> {
    match chars.next()? {
        'n' => out.push('\n'),
        't' => out.push('\t'),
        'r' => out.push('\r'),
        '0' => out.push('\0'),
        '\n' => {
            let rest: String = chars.clone().collect();
            let skipped = rest.len() - rest.trim_start().len();
            for _ in rest[..skipped].chars() {
                chars.next();
            }
        }
        'u' => {
            let code: String = chars
                .by_ref()
                .skip(1)
                .take_while(|each| *each != '}')
                .collect();
            out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
        }
        other => out.push(other),
    }
    Some(())
}

fn interface_texts() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for folder in INTERFACE {
        for file in sources(&root().join(folder)) {
            let text = fs::read_to_string(&file).unwrap_or_default();
            for call in CALLS {
                let pieces = production(&text).split(call).skip(1);
                found.extend(pieces.filter_map(literal));
            }
        }
    }
    found
}

#[test]
fn every_interface_text_has_a_portuguese_translation() {
    let missing: Vec<String> = interface_texts()
        .into_iter()
        .filter(|english| sys::words::portuguese(english).is_none())
        .collect();
    assert!(
        missing.is_empty(),
        "add these to a file of crates/sys/src/words/portuguese/ as `english<TAB>portuguese`: {missing:#?}"
    );
}

#[test]
fn every_translation_belongs_to_a_text_the_interface_still_shows() {
    let shown = interface_texts();
    let unused: Vec<&String> = sys::words::catalog()
        .keys()
        .filter(|english| !shown.contains(*english))
        .collect();
    assert!(
        unused.is_empty(),
        "remove these from crates/sys/src/words/portuguese/, no tr! shows them: {unused:#?}"
    );
}

#[test]
fn texts_are_read_from_the_call_as_the_compiler_reads_them() {
    assert_eq!(
        literal(" \"a \\\"b\\\"\\n\" , x").as_deref(),
        Some("a \"b\"\n")
    );
    assert_eq!(
        literal("\"one \\\n        two\")").as_deref(),
        Some("one two")
    );
    assert_eq!(literal("\"\\u{2192}\")").as_deref(), Some("\u{2192}"));
    assert_eq!(literal("name)"), None);
}

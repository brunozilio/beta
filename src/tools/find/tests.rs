use super::*;
use testkit::{Rig, args};

fn rig() -> Rig {
    Rig::new()
        .with_file("/work/a.rs", "")
        .with_file("/work/src/b.rs", "")
        .with_file("/work/src/deep/c.rs", "")
        .with_file("/work/src/deep/d.ts", "")
        .with_file("/work/.git/config", "")
        .with_file("/work/target/out.rs", "")
        .with_file("/work/node_modules/m.js", "")
}

fn found(input: &str) -> String {
    Find.run(&rig().ctx(), &args(input)).unwrap()
}

#[test]
fn a_pattern_finds_files_at_any_depth_skipping_noise() {
    assert_eq!(
        found(r#"{"pattern":"**/*.rs"}"#),
        "/work/a.rs\n/work/src/b.rs\n/work/src/deep/c.rs"
    );
    assert_eq!(found(r#"{"pattern":"*.rs"}"#), "/work/a.rs");
    assert_eq!(
        found(r#"{"pattern":"*.ts","path":"src/deep"}"#),
        "/work/src/deep/d.ts"
    );
    assert_eq!(found(r#"{"pattern":"*.go"}"#), "No files found");
}

#[test]
fn a_missing_folder_or_pattern_says_what_to_pass() {
    let missing = Find.run(&rig().ctx(), &args(r#"{"pattern":"*","path":"nope"}"#));
    assert!(missing.unwrap_err().contains("nope"));
    let empty = Find.run(&rig().ctx(), &args("{}")).unwrap_err();
    assert!(empty.contains("pattern is missing"));
    assert!(Find.read_only());
    assert_eq!(
        Find.paths(&args(r#"{"pattern":"*","path":"src"}"#)),
        vec!["src"]
    );
}

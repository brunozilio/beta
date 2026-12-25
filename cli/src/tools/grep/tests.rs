use super::*;
use sdk::ports::Files;
use testkit::{Rig, args};

fn rig() -> Rig {
    Rig::new()
        .with_file("/work/a.rs", "fn Main() {}\nlet x = 1;\n")
        .with_file("/work/src/b.rs", "// main entry\n")
        .with_file("/work/target/c.rs", "main\n")
}

fn found(rig: &Rig, input: &str) -> String {
    Grep.run(&rig.ctx(), &args(input)).unwrap()
}

#[test]
fn by_default_it_lists_the_files_that_match() {
    assert_eq!(found(&rig(), r#"{"pattern":"main"}"#), "/work/src/b.rs");
    assert_eq!(
        found(&rig(), r#"{"pattern":"main","-i":true}"#),
        "/work/a.rs\n/work/src/b.rs"
    );
}

#[test]
fn content_prints_path_line_and_text_and_count_prints_counts() {
    let rig = rig();
    assert_eq!(
        found(&rig, r#"{"pattern":"main","output_mode":"content"}"#),
        "/work/src/b.rs:1:// main entry"
    );
    assert_eq!(
        found(
            &rig,
            r#"{"pattern":"main","output_mode":"content","-n":false}"#
        ),
        "/work/src/b.rs:// main entry"
    );
    assert_eq!(
        found(&rig, r#"{"pattern":"\\w","output_mode":"count"}"#),
        "/work/a.rs:2\n/work/src/b.rs:1"
    );
}

#[test]
fn a_path_glob_or_type_narrows_the_search() {
    let rig = Rig::new()
        .with_file("/work/src/A.java", "class A {}\n")
        .with_file("/work/web/a.ts", "class B {}\n")
        .with_file("/work/web/b.tsx", "class C {}\n");
    assert_eq!(
        found(&rig, r#"{"pattern":"class","glob":"*.java"}"#),
        "/work/src/A.java"
    );
    assert_eq!(
        found(&rig, r#"{"pattern":"class","glob":"*.{ts,tsx}"}"#)
            .lines()
            .count(),
        2
    );
    assert_eq!(
        found(&rig, r#"{"pattern":"class","type":"ts"}"#)
            .lines()
            .count(),
        2
    );
    assert_eq!(
        found(&rig, r#"{"pattern":"class","path":"web/b.tsx"}"#),
        "/work/web/b.tsx"
    );
    assert_eq!(
        found(&rig, r#"{"pattern":"class","path":"src"}"#),
        "/work/src/A.java"
    );
}

#[test]
fn an_invalid_pattern_says_how_to_escape() {
    let err = Grep
        .run(&rig().ctx(), &args(r#"{"pattern":"call("}"#))
        .unwrap_err();
    assert!(err.contains("escape special characters"), "{err}");
}

#[test]
fn binary_ignored_and_credential_files_are_skipped() {
    let rig = Rig::new()
        .with_file("/work/.gitignore", "build/\n")
        .with_file("/work/build/Gen.java", "token\n")
        .with_file("/work/lib.jar", "token\0\u{1}")
        .with_file("/work/.env", "token=s3cret\n")
        .with_file("/work/Main.java", "token\n");
    assert_eq!(found(&rig, r#"{"pattern":"token"}"#), "/work/Main.java");
}

#[test]
fn a_long_result_is_paged_with_head_limit_and_offset() {
    let rig = Rig::new().with_file("/work/big.txt", &"hit\n".repeat(300));
    let all = found(&rig, r#"{"pattern":"hit","output_mode":"content"}"#);
    assert_eq!(all.lines().count(), 251);
    assert!(all.ends_with("... 50 more entries; pass offset 250 to see them, or narrow the pattern, path, glob or type"));
    let page = found(
        &rig,
        r#"{"pattern":"hit","output_mode":"content","offset":298,"head_limit":5}"#,
    );
    assert_eq!(page, "/work/big.txt:299:hit\n/work/big.txt:300:hit");
}

#[test]
fn an_empty_pattern_says_what_to_pass() {
    let err = Grep
        .run(&rig().ctx(), &args(r#"{"pattern":""}"#))
        .unwrap_err();
    assert!(err.contains("non-empty"));
    assert!(Grep.read_only());
}

#[test]
fn a_search_finds_nothing_behind_links_that_leave_the_folder_or_land_on_credentials() {
    let rig = Rig::new();
    let links = crate::tools::testing::Links::default();
    for (path, text) in [
        ("/work/sub/a.txt", "plain"),
        ("/work/.env", "K=dummy"),
        ("/outside/secret.txt", "dummy-value"),
    ] {
        links.disk.write(path, text).unwrap();
    }
    links.link("/work/sub/peek", "/outside");
    links.link("/work/sub/notes.txt", "/outside/secret.txt");
    links.link("/work/sub/sample-config", "/work/.env");
    let ctx = ToolCtx {
        files: &links,
        ..rig.ctx()
    };
    let input = args(r#"{"pattern":"dummy|K=|plain","path":"sub","output_mode":"content"}"#);
    assert_eq!(Grep.run(&ctx, &input).unwrap(), "/work/sub/a.txt:1:plain");
}

#[test]
fn a_search_the_person_interrupted_stops_before_reading_files() {
    let rig = rig().cancelled();
    let stopped = Grep
        .run(&rig.ctx(), &args(r#"{"pattern":"main"}"#))
        .unwrap_err();
    assert!(stopped.contains("interrupted"), "{stopped}");
}

#[test]
fn an_option_left_empty_is_an_option_not_given() {
    let rig = rig();
    let plain = found(&rig, r#"{"pattern":"main"}"#);
    assert_eq!(plain, "/work/src/b.rs");
    for name in ["type", "glob", "path", "output_mode"] {
        let empty = format!(r#"{{"pattern":"main","{name}":""}}"#);
        let told = Grep.run(&rig.ctx(), &args(&empty));
        assert_eq!(told.as_ref(), Ok(&plain), "{name}");
    }
}

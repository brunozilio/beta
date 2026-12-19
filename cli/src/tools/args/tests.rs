use super::*;
use json::parse;

#[test]
fn relative_paths_join_the_root_and_absolute_ones_stay() {
    assert_eq!(resolve("/work", "src/a.rs"), "/work/src/a.rs");
    assert_eq!(resolve("/work/", "./a.rs"), "/work/a.rs");
    assert_eq!(resolve("/work", "."), "/work");
    assert_eq!(resolve("/work", "/etc/hosts"), "/etc/hosts");
}

#[test]
fn empty_text_is_refused_with_what_to_pass() {
    let args = parse(r#"{"path":"  "}"#).unwrap();
    assert_eq!(
        filled(&args, "path"),
        Err("path is empty; pass a non-empty string".to_string())
    );
}

#[test]
fn counts_must_be_whole_and_not_negative() {
    let args = parse(r#"{"a":3,"b":-1,"c":1.5}"#).unwrap();
    assert_eq!(count(&args, "a"), Ok(Some(3)));
    assert_eq!(count(&args, "z"), Ok(None));
    assert!(count(&args, "b").is_err());
    assert!(count(&args, "c").is_err());
}

#[test]
fn flags_default_to_false() {
    let args = parse(r#"{"on":true}"#).unwrap();
    assert!(flag(&args, "on"));
    assert!(!flag(&args, "off"));
}

#[test]
fn dots_are_resolved_before_the_path_is_used() {
    assert_eq!(
        resolve("/work", ".agents/worktrees/t1/zz/../../../../src/main.rs"),
        "/work/src/main.rs"
    );
    assert_eq!(resolve("/work", "zz/../../../home/.zshrc"), "/home/.zshrc");
    assert_eq!(resolve("/work", "/a/./b/../c/"), "/a/c");
    assert_eq!(resolve("/work", "../../../.."), "/");
    assert_eq!(resolve("/work", "./"), "/work");
    assert_eq!(resolve("/work", "a//b"), "/work/a/b");
    assert_eq!(resolve("work", "../../x"), "../x");
    assert_eq!(resolve("work", ".."), ".");
}

#[test]
fn the_landing_path_is_the_one_the_guards_are_shown() {
    let rig = testkit::Rig::new();
    let input = parse(r#"{"file_path":"zz/../../etc/passwd"}"#).unwrap();
    let declared = sdk::Tool::declared(&crate::tools::write_file::WriteFile, &rig.ctx(), &input);
    assert_eq!(landing(&rig.ctx(), "zz/../../etc/passwd"), "/etc/passwd");
    assert_eq!(resolve("/", &declared[0]), "/etc/passwd");
}

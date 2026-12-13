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

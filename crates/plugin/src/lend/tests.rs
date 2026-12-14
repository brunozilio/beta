use super::inside;

#[test]
fn a_path_inside_the_workspace_is_lent() {
    assert_eq!(inside("/work", "/work/a/b.rs").unwrap(), "/work/a/b.rs");
    assert_eq!(inside("/work/", "/work").unwrap(), "/work");
    assert_eq!(inside("/work", "/work/a/").unwrap(), "/work/a");
}

#[test]
fn a_path_that_leaves_the_workspace_is_refused() {
    for path in [
        "/etc/passwd",
        "/workshop/a",
        "/work/../etc",
        "/work/./a",
        "work/a",
        "",
    ] {
        assert!(inside("/work", path).is_err(), "{path}");
    }
}

#[test]
fn nothing_is_lent_without_a_workspace() {
    assert!(inside("", "/a").is_err());
    assert!(inside("/", "/a").is_err());
}

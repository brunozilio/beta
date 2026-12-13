use super::team;

fn covered(entries: &str, path: &str) -> bool {
    let config = json::parse(&format!(r#"{{"worktree_exceptions":{entries}}}"#)).unwrap();
    team(&config).iter().any(|each| each.covers(path))
}

#[test]
fn a_repository_glob_holds_only_in_its_own_repository() {
    let pay = r#"[{"folder":"/work/app/services/pay","pattern":"docs/**"},{"folder":"/work/app","pattern":"test.txt"}]"#;
    assert!(covered(pay, "/work/app/services/pay/docs/api.md"));
    assert!(!covered(pay, "/work/app/docs/api.md"));
    assert!(covered(pay, "/work/app/test.txt"));
    assert!(covered(pay, "/work/app/src/test.txt"));
    assert!(!covered(pay, "/work/app/src/main.rs"));
    assert!(!covered(pay, "/elsewhere/test.txt"));
}

#[test]
fn git_internals_are_never_an_exception() {
    let all = r#"[{"folder":"/work/app","pattern":"**"}]"#;
    assert!(covered(all, "/work/app/README.md"));
    assert!(!covered(all, "/work/app/.git/config"));
    assert!(!covered(all, "/work/app/.git"));
    assert!(!covered(
        all,
        "/work/app/services/pay/.git/hooks/pre-commit"
    ));
}

#[test]
fn a_plain_text_a_broken_or_an_empty_pattern_is_never_kept() {
    let broken = r#"["src/a",{"folder":"/work/app","pattern":"src/{a"},{"folder":"/work/app","pattern":" "}]"#;
    assert!(!covered(broken, "/work/app/src/a"));
}

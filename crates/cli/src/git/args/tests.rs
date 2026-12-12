use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn other_arguments_are_not_a_clone() {
    assert_eq!(asked(&words("-p hello")), Ok(None));
    assert_eq!(asked(&[]), Ok(None));
}

#[test]
fn a_clone_takes_the_owner_and_the_pattern() {
    let wanted = asked(&words("git clone brunozilio/big-*"))
        .unwrap()
        .unwrap();
    assert_eq!(wanted.owner, "brunozilio");
    assert_eq!(wanted.pattern, "big-*");
    assert!(wanted.many());
}

#[test]
fn a_name_without_wildcards_is_one_repository() {
    let wanted = asked(&words("git clone brunozilio/beta")).unwrap().unwrap();
    assert!(!wanted.many());
}

#[test]
fn git_without_a_proper_clone_is_refused_with_the_usage() {
    for line in [
        "git",
        "git pull",
        "git clone",
        "git clone big-*",
        "git clone a/b c",
    ] {
        let refused = asked(&words(line)).unwrap_err();
        assert!(refused.contains("git clone <owner>/<repository>"), "{line}");
    }
}

#[test]
fn names_that_could_reach_the_shell_are_refused() {
    for target in ["a;rm/b", "a/b$(x)", "a/b c", "/big-*", "a/"] {
        assert!(wanted(target).is_err(), "{target}");
    }
}

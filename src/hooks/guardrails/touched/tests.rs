use super::{named, opaque};

fn paths(command: &str) -> Vec<String> {
    let found = named(command, "/w");
    found.into_iter().map(|each| each.path).collect()
}

#[test]
fn a_redirection_target_and_the_words_of_a_program_that_may_write_are_named() {
    assert_eq!(paths("echo a > b/c"), ["/w/b/c"]);
    assert_eq!(
        paths("sed -i s/a/b/ x.txt"),
        ["/w/-i", "/w/s/a/b", "/w/x.txt"]
    );
    assert_eq!(paths("sh -c 'rm a'"), ["/w/-c", "/w/rm", "/w/a", "/w/a"]);
    assert!(named("rm -rf build", "/w").iter().all(|each| each.sweeps));
    assert!(named("touch a", "/w").iter().all(|each| !each.sweeps));
}

#[test]
fn a_reader_a_test_runner_and_git_bookkeeping_name_nothing() {
    for harmless in [
        "npx cypress run --spec cypress/e2e/orders/new.cy.ts",
        "python3 -m pytest tests/acceptance/test_login.py",
        "git add tests/acceptance && git commit -m 'test: x'",
        "git -C sub diff tests/acceptance",
        "cat tests/acceptance/login.spec.ts | head",
        "X=1 make test",
    ] {
        assert!(paths(harmless).is_empty(), "{harmless}");
    }
}

#[test]
fn a_program_that_rewrites_files_it_does_not_name_is_opaque() {
    for hidden in [
        "git apply fix.patch",
        "git -C sub checkout -- .",
        "git restore .",
        "git stash pop",
        "patch -p1 < fix.patch",
        "python3 -c \"open('a','w')\"",
        "perl -pi -e 's/a/b/' a",
        "ruby -e 'File.write(1)'",
        "node --eval 'x'",
        "php -r 'x'",
        "sh -c 'git apply fix.patch'",
    ] {
        assert!(opaque(hidden).is_some(), "{hidden}");
    }
    for plain in [
        "git commit -m 'apply the patch'",
        "python3 -m pytest",
        "node scripts/build.js",
        "make test",
        "perl script.pl",
    ] {
        assert_eq!(opaque(plain), None, "{plain}");
    }
}

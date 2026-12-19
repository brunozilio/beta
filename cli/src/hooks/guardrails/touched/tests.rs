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

#[test]
fn a_formatter_or_a_fixer_names_what_it_is_given_as_a_sweep() {
    for (command, path) in [
        ("npx prettier --write src/main", "/w/src/main"),
        ("pnpm exec eslint --fix .", "/w"),
        ("prettier -w 'src/**/*.ts'", "/w/src"),
        ("python3 -m black tests", "/w/tests"),
        ("uv run ruff format app", "/w/app"),
        ("ruff check --fix app", "/w/app"),
        ("gofmt -w cmd", "/w/cmd"),
        ("./node_modules/.bin/eslint --fix-type layout lib", "/w/lib"),
    ] {
        let found = named(command, "/w");
        let swept = |each: &super::Named| each.sweeps && each.path == path;
        assert!(found.iter().any(swept), "{command}: {:?}", paths(command));
        assert_eq!(opaque(command), None, "{command}");
    }
}

#[test]
fn a_formatter_given_no_place_and_a_git_command_that_moves_the_tree_are_opaque() {
    for hidden in [
        "npx prettier --write",
        "eslint --fix",
        "npm run lint -- --fix",
        "cargo fmt",
        "cargo fmt --all",
        "cargo clippy --fix --allow-dirty",
        "cargo fix",
        "go fmt ./...",
        "dotnet format",
        "mvn spotless:apply",
        "./gradlew spotlessApply",
        "./gradlew ktlintFormat",
        "black",
        "sh -c 'rustfmt'",
        "git reset --hard HEAD~1",
        "git merge main",
        "git pull --rebase",
        "git rebase origin/main",
        "git cherry-pick abc123",
        "git revert HEAD",
        "git switch main",
        "git clean -fd",
        "git -C sub am fix.mbox",
    ] {
        assert!(opaque(hidden).is_some(), "{hidden}");
    }
}

#[test]
fn a_check_a_test_run_and_git_that_keeps_the_tree_are_not_rewriters() {
    for plain in [
        "cargo fmt --check",
        "npx prettier --check .",
        "black --check --diff .",
        "dotnet format --verify-no-changes",
        "npx eslint .",
        "pytest --fixtures tests/acceptance",
        "npx cypress run --spec cypress/e2e/orders/new.cy.ts",
        "cargo test --all",
        "cargo clippy --all-targets",
        "mvn verify",
        "./gradlew test",
        "git reset HEAD~1",
        "git reset --soft HEAD~1",
        "git commit --fixup abc123",
        "git fetch origin",
    ] {
        assert_eq!(opaque(plain), None, "{plain}");
        let swept = named(plain, "/w").iter().any(|each| each.sweeps);
        assert!(!swept, "{plain}: {:?}", paths(plain));
    }
}

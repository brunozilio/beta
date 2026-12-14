use super::Frozen;
use crate::hooks::guardrails::testing::{attempt, edit, read};

fn tree() -> String {
    toolbox::brand::fill("/work/app/{folder}/worktrees/ABC-1")
}

fn list() -> (String, String) {
    let tree = tree();
    (
        format!("{tree}.frozen"),
        "src/test/OrderIT.java\ncypress/e2e/orders/\n".to_string(),
    )
}

#[test]
fn frozen_tests_and_their_list_cannot_be_edited_but_the_code_can() {
    let tree = tree();
    let (path, text) = list();
    let frozen = |file: &str| edit(&[&format!("{tree}/{file}")]).with_file(&path, &text);
    let test = Frozen
        .check(&frozen("src/test/OrderIT.java").get(), &[])
        .unwrap_err();
    assert!(test.contains("only a person changes a frozen test"));
    assert!(
        Frozen
            .check(&frozen("cypress/e2e/orders/new.cy.ts").get(), &[])
            .is_err()
    );
    let list = edit(&[&path]).with_file(&path, &text);
    assert!(Frozen.check(&list.get(), &[]).is_err());
    assert!(
        Frozen
            .check(&frozen("src/main/Order.java").get(), &[])
            .is_ok()
    );
    let looked = read(&[&format!("{tree}/src/test/OrderIT.java")]).with_file(&path, &text);
    assert!(Frozen.check(&looked.get(), &[]).is_ok());
}

#[test]
fn before_the_list_exists_the_tests_are_free_to_write() {
    let tree = tree();
    let free = edit(&[&format!("{tree}/src/test/OrderIT.java")]);
    assert!(Frozen.check(&free.get(), &[]).is_ok());
    let first = edit(&[&format!("{tree}.frozen")]);
    assert!(Frozen.check(&first.get(), &[]).is_ok());
}

#[test]
fn a_command_that_would_change_a_frozen_test_is_refused_and_one_that_reads_it_runs() {
    let tree = tree();
    let (path, text) = list();
    let folder = format!(r#""folder":"{tree}""#);
    let run = |command: &str| {
        attempt(
            "Bash",
            &format!(r#"{{"command":"{command}",{folder}}}"#),
            &[tree.as_str()],
        )
        .with_file(&path, &text)
    };
    assert!(
        Frozen
            .check(&run("sed -i s/1/2/ src/test/OrderIT.java").get(), &[])
            .is_err()
    );
    assert!(Frozen.check(&run("rm ../ABC-1.frozen").get(), &[]).is_err());
    assert!(
        Frozen
            .check(&run("cat src/test/OrderIT.java").get(), &[])
            .is_ok()
    );
    assert!(
        Frozen
            .check(&run("sed -i s/1/2/ src/main/Order.java").get(), &[])
            .is_ok()
    );
}

#[test]
fn a_command_run_above_the_worktree_is_held_by_the_paths_it_names() {
    let (path, text) = list();
    let run = |command: &str| {
        attempt(
            "Bash",
            &format!(r#"{{"command":"{command}","folder":"/work"}}"#),
            &["/work"],
        )
        .with_file(&path, &text)
    };
    let tree = &toolbox::brand::fill("app/{folder}/worktrees/ABC-1");
    assert!(
        Frozen
            .check(
                &run(&format!("sed -i s/1/2/ {tree}/src/test/OrderIT.java")).get(),
                &[]
            )
            .is_err()
    );
    assert!(
        Frozen
            .check(&run(&format!("rm {tree}.frozen")).get(), &[])
            .is_err()
    );
    assert!(
        Frozen
            .check(
                &run(&format!("sed -i s/1/2/ {tree}/src/main/Order.java")).get(),
                &[]
            )
            .is_ok()
    );
}

fn ran(command: &str) -> Result<(), String> {
    let tree = tree();
    let (path, text) = list();
    let args = json::Value::Object(vec![(
        "command".to_string(),
        json::Value::String(command.to_string()),
    )]);
    let held = attempt("Bash", &args.to_json(), &[tree.as_str()]).with_file(&path, &text);
    Frozen.check(&held.get(), &[])
}

#[test]
fn a_frozen_test_named_by_a_pattern_a_way_around_or_an_unknown_program_is_refused() {
    for changing in [
        "perl -pi -e 's/1/2/' src/test/OrderIT.java",
        "rm src/test/OrderIT.jav?",
        "rm src/test/Order*",
        "rm src/main/../test/OrderIT.java",
        "rm -rf src/test",
        "rm -rf src/te*",
        "mv src src.old",
        "echo x > src/test/OrderIT.java",
        "cat a >> 'src/test/OrderIT.java'",
        "cp a.java src/test/OrderIT.java",
        "truncate -s 0 cypress/e2e/orders/new.cy.ts",
        "rm cypress/e2e/orders/*.ts",
        "sh -c 'sed -i s/1/2/ src/test/OrderIT.java'",
        "rm ../ABC-1.froze?",
    ] {
        let reason = ran(changing).unwrap_err();
        assert!(reason.contains("is frozen"), "{changing}");
    }
}

#[test]
fn a_program_that_rewrites_files_without_naming_them_is_not_run_beside_frozen_tests() {
    for hidden in [
        "git apply fix.patch",
        "git checkout -- .",
        "git restore .",
        "git stash",
        "patch -p1 < fix.patch",
        "python3 -c \"open('x','w')\"",
    ] {
        let reason = ran(hidden).unwrap_err();
        assert!(
            reason.contains("can rewrite files it does not name"),
            "{hidden}"
        );
    }
}

#[test]
fn running_reading_and_committing_a_frozen_test_still_works() {
    for fine in [
        "npx cypress run --spec cypress/e2e/orders/new.cy.ts",
        "mvn -Dtest=OrderIT test",
        "git add src/test/OrderIT.java && git commit -m 'test: order'",
        "make test 2>&1 | tail -20",
        "rm -rf target",
        "rm src/main/Old.java && touch src/main/New.java",
        "grep -c x src/test/OrderIT.java > /tmp/count",
    ] {
        assert_eq!(ran(fine), Ok(()), "{fine}");
    }
}

#[test]
fn without_a_list_every_command_is_free() {
    let tree = tree();
    let free = attempt(
        "Bash",
        r#"{"command":"git apply fix.patch"}"#,
        &[tree.as_str()],
    );
    assert!(Frozen.check(&free.get(), &[]).is_ok());
}

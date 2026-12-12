use super::Frozen;
use crate::hooks::guardrails::testing::{attempt, edit, read};
use sdk::Guardrail;

fn tree() -> String {
    sys::brand::fill("/work/app/{folder}/worktrees/ABC-1")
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
    let tree = &sys::brand::fill("app/{folder}/worktrees/ABC-1");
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

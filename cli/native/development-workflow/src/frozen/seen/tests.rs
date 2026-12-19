use super::{Found, Seen, under};
use sdk::ports::Files;
use testkit::Memory;

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn a_folder_is_walked_down_to_its_files() {
    let files = Memory::default();
    files.write("/w/e2e/a.ts", "a").unwrap();
    files.write("/w/e2e/deep/b.ts", "b").unwrap();
    let mut found = Vec::new();
    under(&files, "/w/e2e", &mut found);
    found.sort();
    assert_eq!(found, ["/w/e2e/a.ts", "/w/e2e/deep/b.ts"]);
}

#[test]
fn a_thread_is_compared_once_with_what_it_noted_and_another_thread_with_nothing() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    seen.note(&files, "s/main", &paths(&["/w/a", "/w/b"]), false);
    files.write("/w/a", "two").unwrap();
    files.write("/w/b", "new").unwrap();
    assert_eq!(seen.compare(&files, "s/other"), Found::default());
    let found = seen.compare(&files, "s/main");
    assert_eq!(found.changed, ["/w/a", "/w/b"]);
    assert!(seen.damaged("/w/a") && !seen.damaged("/w/c"));
    assert_eq!(seen.compare(&files, "s/main"), Found::default());
}

#[test]
fn a_changed_file_stays_known_until_it_is_as_it_was() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    seen.note(&files, "t", &paths(&["/w/a"]), false);
    files.write("/w/a", "two").unwrap();
    seen.compare(&files, "t");
    seen.note(&files, "t", &paths(&["/w/a"]), false);
    files.write("/w/a", "three").unwrap();
    assert_eq!(seen.compare(&files, "t").changed, ["/w/a"]);
    seen.note(&files, "t", &paths(&["/w/a"]), true);
    assert_eq!(seen.compare(&files, "t").changed, ["/w/a"]);
    seen.note(&files, "t", &paths(&["/w/a"]), true);
    files.write("/w/a", "one").unwrap();
    assert_eq!(seen.compare(&files, "t").restored, ["/w/a"]);
    assert!(!seen.damaged("/w/a"));
}

#[test]
fn a_file_is_fresh_only_at_the_comparison_that_finds_it_changed() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    seen.note(&files, "t", &paths(&["/w/a"]), false);
    files.write("/w/a", "two").unwrap();
    let found = seen.compare(&files, "t");
    assert_eq!(
        (found.fresh, found.changed),
        (paths(&["/w/a"]), paths(&["/w/a"]))
    );
    seen.note(&files, "t", &paths(&["/w/a"]), false);
    files.write("/w/a", "three").unwrap();
    let again = seen.compare(&files, "t");
    assert_eq!(again.changed, ["/w/a"]);
    assert_eq!(again.fresh, Vec::<String>::new());
}

#[test]
fn a_restore_that_was_asked_for_is_judged_once_at_the_next_comparison() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    let watched = paths(&["/w/a"]);
    seen.note(&files, "t", &watched, false);
    files.write("/w/a", "two").unwrap();
    seen.compare(&files, "t");
    seen.ask("git restore", &watched);
    seen.note(&files, "t", &watched, false);
    let still = seen.compare(&files, "t");
    assert_eq!(still.changed, ["/w/a"]);
    assert_eq!(still.fresh, Vec::<String>::new());
    seen.note(&files, "t", &watched, false);
    assert_eq!(seen.compare(&files, "t"), Found::default());
    files.write("/w/a", "one").unwrap();
    seen.note(&files, "t", &watched, false);
    assert_eq!(seen.compare(&files, "t").restored, ["/w/a"]);
}

#[test]
fn a_restore_run_while_another_thread_works_is_not_a_change_of_its_command() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    let watched = paths(&["/w/a"]);
    seen.note(&files, "main", &watched, false);
    files.write("/w/a", "two").unwrap();
    seen.compare(&files, "main");
    seen.note(&files, "helper", &watched, false);
    files.write("/w/a", "one").unwrap();
    seen.note(&files, "main", &watched, false);
    assert_eq!(seen.compare(&files, "main").restored, ["/w/a"]);
    assert_eq!(seen.compare(&files, "helper"), Found::default());
    assert!(!seen.damaged("/w/a"));
}

#[test]
fn the_command_asked_for_is_known_only_while_every_file_it_restores_differs() {
    let files = Memory::default();
    files.write("/w/a", "one").unwrap();
    let seen = Seen::default();
    let watched = paths(&["/w/a"]);
    assert!(!seen.asks("git restore"));
    seen.note(&files, "t", &watched, false);
    files.write("/w/a", "two").unwrap();
    seen.compare(&files, "t");
    seen.ask("git restore", &watched);
    assert!(seen.asks("git restore") && !seen.asks("git restore ."));
    files.write("/w/a", "one").unwrap();
    seen.note(&files, "t", &watched, false);
    seen.compare(&files, "t");
    assert!(!seen.asks("git restore"));
    seen.note(&files, "t", &watched, false);
    files.write("/w/a", "two").unwrap();
    seen.compare(&files, "t");
    assert!(!seen.asks("git restore"));
}

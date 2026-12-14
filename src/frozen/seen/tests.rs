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

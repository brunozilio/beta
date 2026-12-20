use crate::files;
use crate::people::{Keyed, add, password, remove};
use access::{Identity, Principal, Role};
use std::path::PathBuf;

const RIGHT: &str = "correct horse";

fn scratch(name: &str) -> (PathBuf, Keyed) {
    let home = std::env::temp_dir().join(format!("remote-marks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    (home.clone(), Keyed { home })
}

#[test]
fn a_mark_finds_the_person_but_opens_nothing_itself() {
    let (home, identity) = scratch("finds");
    let key = add(&home, "bia", Role::Viewer).unwrap();
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    let signed = identity.signed("ana", RIGHT).unwrap();
    for (credential, name) in [(&key, "bia"), (&signed, "ana")] {
        let mark = identity.mark(credential).unwrap();
        assert_ne!(&mark, credential);
        assert_eq!(identity.marked(&mark).unwrap().name, name);
        assert_eq!(identity.identify(&mark), None);
        assert_eq!(identity.mark(&mark), None);
    }
    let owner = identity.mark(&files::key(&home).unwrap()).unwrap();
    assert_eq!(identity.marked(&owner), Some(Principal::owner()));
    assert_eq!(identity.mark("guess"), None);
    assert_eq!(identity.marked("guess"), None);
    assert_eq!(identity.marked(""), None);
}

#[test]
fn what_is_kept_in_the_file_of_people_is_no_credential() {
    let (home, identity) = scratch("file");
    add(&home, "bia", Role::Viewer).unwrap();
    let kept = files::load(&home, "people.json").to_json();
    let digest = kept.split("\"digest\":\"").nth(1).unwrap();
    let digest = digest.split('"').next().unwrap();
    assert_eq!(identity.mark(digest), None);
    assert_eq!(identity.marked(digest), None);
}

#[test]
fn a_new_password_or_a_removal_ends_the_mark() {
    let (home, identity) = scratch("ends");
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    let mark = identity
        .mark(&identity.signed("ana", RIGHT).unwrap())
        .unwrap();
    password(&home, "ana", None, "another horse").unwrap();
    assert_eq!(identity.marked(&mark), None);
    let mark = identity
        .mark(&identity.signed("ana", "another horse").unwrap())
        .unwrap();
    remove(&home, "ana").unwrap();
    password(&home, "ana", Some(Role::Viewer), "another horse").unwrap();
    assert_eq!(identity.marked(&mark), None);
}

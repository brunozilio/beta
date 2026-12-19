use super::{Keyed, add, all, remove};
use crate::files;
use access::{Identity, Principal, Role};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("remote-people-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

#[test]
fn each_person_enters_with_a_key_of_their_own_until_it_is_removed() {
    let home = scratch("keys");
    let identity = Keyed { home: home.clone() };
    let ana = add(&home, "ana@acme.com", Role::Viewer).unwrap();
    let bia = add(&home, "bia", Role::Operator).unwrap();
    assert_ne!(ana, bia);
    assert!(files::is_key(&ana));
    let found = identity.identify(&ana).unwrap();
    assert_eq!(
        (found.name.as_str(), found.role),
        ("ana@acme.com", Role::Viewer)
    );
    remove(&home, "ana@acme.com").unwrap();
    assert_eq!(identity.identify(&ana), None);
    assert_eq!(identity.identify(&bia).unwrap().role, Role::Operator);
    assert!(remove(&home, "ana@acme.com").is_err());
    let owner = files::key(&home).unwrap();
    assert_eq!(identity.identify(&owner), Some(Principal::owner()));
    assert_eq!(identity.identify(""), None);
}

#[test]
fn the_key_itself_is_never_kept() {
    let home = scratch("digest");
    let key = add(&home, "ana", Role::Viewer).unwrap();
    let kept = std::fs::read_to_string(files::folder(&home).join("people.json")).unwrap();
    assert!(!kept.contains(&key));
}

#[test]
fn a_name_is_plain_and_taken_once() {
    let home = scratch("names");
    add(&home, "ana", Role::Viewer).unwrap();
    for wrong in ["", "ana", "owner", "a b", "x\n", &"x".repeat(65)] {
        assert!(add(&home, wrong, Role::Viewer).is_err(), "{wrong:?}");
    }
    assert_eq!(all(&home).len(), 1);
}

use crate::people::{Keyed, add, password, remove};
use access::{Identity, Role};
use std::path::PathBuf;

const RIGHT: &str = "correct horse";

fn scratch(name: &str) -> (PathBuf, Keyed) {
    let home = std::env::temp_dir().join(format!("remote-password-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    (home.clone(), Keyed { home })
}

#[test]
fn a_person_signs_in_with_their_name_and_password() {
    let (home, identity) = scratch("enters");
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    let entry = identity.signed("ana", RIGHT).unwrap();
    let found = identity.identify(&entry).unwrap();
    assert_eq!((found.name.as_str(), found.role), ("ana", Role::Admin));
    for (name, given) in [
        ("ana", "wrong horse"),
        ("bia", RIGHT),
        ("ana", ""),
        ("", ""),
    ] {
        assert_eq!(identity.signed(name, given), None, "{name} {given}");
    }
    assert_eq!(identity.identify(RIGHT), None);
}

#[test]
fn a_new_password_or_a_removal_ends_what_the_former_one_opened() {
    let (home, identity) = scratch("ends");
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    let entry = identity.signed("ana", RIGHT).unwrap();
    password(&home, "ana", None, "another horse").unwrap();
    assert_eq!(identity.identify(&entry), None);
    assert_eq!(identity.signed("ana", RIGHT), None);
    let entry = identity.signed("ana", "another horse").unwrap();
    remove(&home, "ana").unwrap();
    assert_eq!(identity.identify(&entry), None);
}

#[test]
fn the_key_someone_was_given_works_as_their_password_and_only_theirs() {
    let (home, identity) = scratch("keyed");
    let key = add(&home, "bia", Role::Viewer).unwrap();
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    assert_eq!(identity.signed("bia", &key), Some(key.clone()));
    assert_eq!(identity.signed("ana", &key), None);
}

#[test]
fn a_weak_password_a_reserved_name_and_a_missing_role_are_refused_and_nothing_readable_is_kept() {
    let (home, _) = scratch("kept");
    let admin = Some(Role::Admin);
    assert!(password(&home, "ana", admin, "short").is_err());
    assert!(password(&home, "ana", admin, &"x".repeat(300)).is_err());
    assert!(password(&home, "owner", admin, RIGHT).is_err());
    assert!(password(&home, "a b", admin, RIGHT).is_err());
    assert!(password(&home, "ana", None, RIGHT).is_err());
    password(&home, "ana", admin, RIGHT).unwrap();
    let kept = std::fs::read_to_string(crate::files::folder(&home).join("people.json")).unwrap();
    assert!(!kept.contains(RIGHT));
}

#[test]
fn a_person_who_changes_their_password_ends_the_key_they_were_given() {
    let (home, keyed) = scratch("renewed");
    let key = add(&home, "ana", Role::Viewer).unwrap();
    assert!(keyed.signed("ana", &key).is_some());
    keyed.renew("ana", "a password of hers").unwrap();
    assert!(keyed.signed("ana", &key).is_none());
    assert!(keyed.signed("ana", "a password of hers").is_some());
    assert!(keyed.renew("ana", "short").is_err());
    assert!(keyed.renew("nobody", "a password of hers").is_err());
    let _ = std::fs::remove_dir_all(&home);
}

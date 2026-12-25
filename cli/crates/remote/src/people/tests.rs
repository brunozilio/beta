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

#[test]
fn a_person_whose_file_still_holds_passkeys_signs_in_with_the_password() {
    let home = scratch("older");
    let identity = Keyed { home: home.clone() };
    super::password(&home, "ana", Some(Role::Admin), "correct horse").unwrap();
    let key = add(&home, "bia", Role::Viewer).unwrap();
    let file = files::folder(&home).join("people.json");
    let held = r#""passkeys":[{"id":"one","key":"BAQE","name":"Mac","count":4,"added":1,"used":9}],"name":"#;
    let older = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, older.replace(r#""name":"#, held)).unwrap();
    let kept = || std::fs::read_to_string(&file).unwrap();
    assert_eq!(kept().matches("passkeys").count(), 2);
    let signs = |password: &str| {
        let credential = identity.signed("ana", password)?;
        let mark = identity.mark(&credential)?;
        identity.marked(&mark)
    };
    assert_eq!(signs("correct horse").unwrap().role, Role::Admin);
    assert_eq!(signs("wrong horse"), None);
    assert_eq!(identity.identify(&key).unwrap().name, "bia");
    identity.renew("ana", "another horse").unwrap();
    assert!(!kept().contains("passkeys"));
    assert!(signs("another horse").is_some() && signs("correct horse").is_none());
    assert_eq!(all(&home).len(), 2);
}

#[test]
fn changes_made_at_once_are_all_kept() {
    let home = scratch("at-once");
    std::thread::scope(|scope| {
        for at in 0..12 {
            let home = &home;
            scope.spawn(move || add(home, &format!("p{at}"), Role::Viewer).unwrap());
        }
    });
    assert_eq!(all(&home).len(), 12);
}

use crate::people::{Keyed, add, all, drop_named, password, remove};
use access::{Identity, Passkey, Passkeys, Role};
use std::path::PathBuf;

const RIGHT: &str = "correct horse";

fn scratch(name: &str) -> (PathBuf, Keyed) {
    let home = std::env::temp_dir().join(format!("remote-passkeys-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    password(&home, "ana", Some(Role::Admin), RIGHT).unwrap();
    (home.clone(), Keyed { home })
}

fn passkey(id: &str, name: &str) -> Passkey {
    Passkey {
        id: id.to_string(),
        key: vec![4; 65],
        name: name.to_string(),
        count: 0,
        added: 1,
        used: 0,
    }
}

#[test]
fn a_kept_passkey_opens_as_its_owner_and_remembers_its_use() {
    let (home, identity) = scratch("opens");
    identity.keep("ana", passkey("one", "Mac")).unwrap();
    let entry = identity.used("one", 4, 9).unwrap();
    let found = identity.identify(&entry).unwrap();
    assert_eq!((found.name.as_str(), found.role), ("ana", Role::Admin));
    let (person, kept) = identity.find("one").unwrap();
    assert_eq!((person.as_str(), kept.count, kept.used), ("ana", 4, 9));
    assert!(identity.used("one", 4, 10).unwrap_err().contains("copied"));
    assert!(identity.used("two", 1, 10).is_err());
    assert_eq!(identity.identify("one"), None);
    assert!(identity.signed("ana", RIGHT).is_some());
    assert_eq!(all(&home)[0].passkeys.len(), 1);
}

#[test]
fn removing_the_passkey_or_the_person_ends_what_it_opened() {
    let (home, identity) = scratch("ends");
    identity.keep("ana", passkey("one", "Mac")).unwrap();
    identity.keep("ana", passkey("two", "Mac")).unwrap();
    let (one, two) = (
        identity.used("one", 0, 1).unwrap(),
        identity.used("two", 0, 1).unwrap(),
    );
    assert_eq!(identity.of("ana")[1].name, "Mac 2");
    identity.forget("ana", "one").unwrap();
    assert!(identity.forget("ana", "one").is_err());
    assert_eq!(identity.identify(&one), None);
    assert!(identity.identify(&two).is_some());
    remove(&home, "ana").unwrap();
    assert_eq!(identity.identify(&two), None);
    password(&home, "ana", Some(Role::Viewer), RIGHT).unwrap();
    assert_eq!(identity.identify(&two), None);
}

#[test]
fn a_new_password_leaves_the_passkeys_as_they_are() {
    let (home, identity) = scratch("password");
    identity.keep("ana", passkey("one", "Mac")).unwrap();
    let entry = identity.used("one", 0, 1).unwrap();
    password(&home, "ana", None, "another horse").unwrap();
    assert!(identity.identify(&entry).is_some());
}

#[test]
fn a_passkey_has_one_owner_and_only_someone_with_access_has_any() {
    let (home, identity) = scratch("owner");
    add(&home, "bia", Role::Viewer).unwrap();
    identity.keep("ana", passkey("one", "")).unwrap();
    assert!(identity.keep("bia", passkey("one", "x")).is_err());
    assert!(identity.keep("eve", passkey("two", "x")).is_err());
    assert!(identity.handle("eve").is_none());
    assert_ne!(identity.handle("ana"), identity.handle("bia"));
    assert_eq!(identity.handle("ana").unwrap().len(), 32);
    assert_eq!(identity.of("ana")[0].name, "Passkey");
    assert!(identity.forget("bia", "one").is_err());
    for at in 1..20 {
        identity
            .keep("ana", passkey(&format!("k{at}"), "Mac"))
            .unwrap();
    }
    assert!(identity.keep("ana", passkey("more", "Mac")).is_err());
}

#[test]
fn whoever_runs_the_server_takes_one_by_its_name_or_all() {
    let (home, identity) = scratch("named");
    identity.keep("ana", passkey("one", "Mac\u{7}")).unwrap();
    identity.keep("ana", passkey("two", "Phone")).unwrap();
    assert!(drop_named(&home, "ana", Some("Tablet")).is_err());
    assert!(drop_named(&home, "eve", None).is_err());
    drop_named(&home, "ana", Some("Mac")).unwrap();
    assert_eq!(identity.of("ana")[0].id, "two");
    drop_named(&home, "ana", None).unwrap();
    assert!(identity.of("ana").is_empty());
    assert!(drop_named(&home, "ana", None).is_err());
}

#[test]
fn changes_made_at_once_are_all_kept() {
    let (home, _) = scratch("at-once");
    std::thread::scope(|scope| {
        for at in 0..12 {
            let home = home.clone();
            scope.spawn(move || {
                let identity = Keyed { home };
                identity
                    .keep("ana", passkey(&format!("k{at}"), "Mac"))
                    .unwrap();
                assert_eq!(
                    identity
                        .of("ana")
                        .iter()
                        .filter(|each| each.id == format!("k{at}"))
                        .count(),
                    1
                );
            });
        }
    });
    assert_eq!(all(&home)[0].passkeys.len(), 12);
}

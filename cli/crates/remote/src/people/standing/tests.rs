use super::super::{Keyed, add, all, password};
use super::{admit, assign};
use crate::people::marks;
use access::{Identity, Passkeys, Role};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("remote-standing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn role(home: &std::path::Path, name: &str) -> (Role, bool) {
    let found = all(home)
        .into_iter()
        .find(|each| each.name == name)
        .unwrap();
    (found.role, found.off)
}

#[test]
fn a_deactivated_person_cannot_enter_until_reactivated_and_keeps_the_role() {
    let home = scratch("off");
    let identity = Keyed { home: home.clone() };
    add(&home, "boss", Role::Admin).unwrap();
    let key = add(&home, "ana", Role::Operator).unwrap();
    password(&home, "ana", None, "a long password").unwrap();
    let mark = identity.mark(&key).unwrap();
    admit(&home, "ana", false).unwrap();
    assert_eq!(identity.identify(&key), None);
    assert_eq!(identity.mark(&key), None);
    assert_eq!(identity.marked(&mark), None);
    assert_eq!(identity.known("ana"), None);
    assert_eq!(identity.signed("ana", "a long password"), None);
    assert_eq!(role(&home, "ana"), (Role::Operator, true));
    admit(&home, "ana", true).unwrap();
    assert_eq!(identity.identify(&key).unwrap().role, Role::Operator);
    assert!(marks::find(&home, &mark).is_some());
    assert!(identity.signed("ana", "a long password").is_some());
}

#[test]
fn a_deactivated_person_keeps_their_passkeys_but_none_opens() {
    let home = scratch("passkeys");
    let identity = Keyed { home: home.clone() };
    add(&home, "ana", Role::Viewer).unwrap();
    let passkey = access::Passkey {
        id: "key-1".to_string(),
        key: vec![1, 2, 3],
        name: "Mac".to_string(),
        count: 0,
        added: 1,
        used: 0,
    };
    identity.keep("ana", passkey).unwrap();
    admit(&home, "ana", false).unwrap();
    assert_eq!(identity.find("key-1"), None);
    assert_eq!(identity.of("ana").len(), 1);
}

#[test]
fn a_role_changes_in_place_and_never_to_owner() {
    let home = scratch("roles");
    add(&home, "ana", Role::Viewer).unwrap();
    assign(&home, "ana", Role::Approver).unwrap();
    assert_eq!(role(&home, "ana"), (Role::Approver, false));
    assert!(assign(&home, "ana", Role::Owner).is_err());
    assert!(assign(&home, "nobody", Role::Viewer).is_err());
    assert!(admit(&home, "nobody", false).is_err());
}

#[test]
fn the_last_active_administrator_is_never_demoted_or_deactivated() {
    let home = scratch("last");
    add(&home, "ana", Role::Admin).unwrap();
    add(&home, "bia", Role::Viewer).unwrap();
    let last = assign(&home, "ana", Role::Operator).unwrap_err();
    assert!(last.contains("at least one active administrator"), "{last}");
    assert!(admit(&home, "ana", false).is_err());
    assert_eq!(role(&home, "ana"), (Role::Admin, false));
    assign(&home, "bia", Role::Admin).unwrap();
    admit(&home, "ana", false).unwrap();
    assert!(admit(&home, "bia", false).is_err());
    assert!(assign(&home, "bia", Role::Viewer).is_err());
    assign(&home, "ana", Role::Viewer).unwrap();
    admit(&home, "ana", true).unwrap();
    assert_eq!(role(&home, "ana"), (Role::Viewer, false));
}

#[test]
fn a_server_without_administrators_among_its_people_changes_freely() {
    let home = scratch("none");
    add(&home, "ana", Role::Operator).unwrap();
    admit(&home, "ana", false).unwrap();
    assign(&home, "ana", Role::Viewer).unwrap();
    assert_eq!(role(&home, "ana"), (Role::Viewer, true));
}

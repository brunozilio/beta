use super::*;

fn scratch(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("remote-roles-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    path
}

const KINDS: [&str; 7] = [
    "ping", "stop", "phones", "update", "register", "view", "phone",
];

fn allowed(keys: &Keys, given: &str) -> Vec<&'static str> {
    let kinds = KINDS.into_iter();
    kinds.filter(|kind| keys.admits(kind, given)).collect()
}

#[test]
fn each_role_has_its_own_key_made_from_the_secret_and_its_label() {
    let secret = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
    let keys = [Role::Control, Role::Session, Role::Viewer].map(|role| role.key(secret));
    assert!(keys.iter().all(|key| key.len() == 64 && key != secret));
    assert_ne!(keys[0], keys[1]);
    assert_ne!(keys[1], keys[2]);
    assert_ne!(keys[0], keys[2]);
    assert_eq!(Role::Viewer.key(secret), keys[2]);
    assert_ne!(Role::Viewer.key(&secret.replace('0', "1")), keys[2]);
}

#[test]
fn a_key_opens_only_what_its_role_may_do() {
    let home = scratch("admits");
    let keys = Keys::of(&home).unwrap();
    let phone = files::key(&home).unwrap();
    assert_eq!(allowed(&keys, &phone), ["ping"]);
    let viewer = Role::Viewer.held(&home).unwrap();
    assert_eq!(allowed(&keys, &viewer), ["ping", "view"]);
    let session = Role::Session.held(&home).unwrap();
    assert_eq!(allowed(&keys, &session), ["ping", "register"]);
    let control = Role::Control.held(&home).unwrap();
    assert_eq!(
        allowed(&keys, &control),
        ["ping", "stop", "phones", "update"]
    );
}

#[test]
fn the_secret_itself_an_empty_key_and_an_unknown_message_open_nothing() {
    let home = scratch("nothing");
    let keys = Keys::of(&home).unwrap();
    let secret = files::secret(&home).unwrap();
    assert!(allowed(&keys, &secret).is_empty());
    assert!(allowed(&keys, "").is_empty());
    let control = Role::Control.held(&home).unwrap();
    assert!(!keys.admits("anything", &control));
    assert!(!keys.admits("", &control));
}

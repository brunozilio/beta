use super::{all, forget, mail, photo, portray, present, speak};
use crate::people::{add, remove};
use access::Role;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("remote-profiles-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

fn mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_person_keeps_a_name_and_a_photo_of_their_own_in_private_files() {
    let home = scratch("kept");
    present(&home, "sso:x1", "  Ana Lima ").unwrap();
    portray(&home, "sso:x1", Some((b"png-bytes", "png"))).unwrap();
    let kept = all(&home);
    assert_eq!(
        (kept[0].id.as_str(), kept[0].name.as_str()),
        ("sso:x1", "Ana Lima")
    );
    assert!(kept[0].photo.ends_with(".png"));
    assert_eq!(photo(&home, "sso:x1").unwrap(), b"png-bytes");
    let shelf = home.join("remote/photos");
    assert_eq!(mode(&shelf), 0o700);
    assert_eq!(mode(&shelf.join(&kept[0].photo)), 0o600);
    assert_eq!(mode(&home.join("remote/profiles.json")), 0o600);
    assert_eq!(photo(&home, "bia"), None);
}

#[test]
fn a_new_photo_replaces_the_old_file_and_removing_everything_forgets_the_person() {
    let home = scratch("replaced");
    portray(&home, "ana", Some((b"one", "jpg"))).unwrap();
    let first = all(&home)[0].photo.clone();
    portray(&home, "ana", Some((b"two", "webp"))).unwrap();
    let shelf = home.join("remote/photos");
    assert!(!shelf.join(&first).exists());
    assert_eq!(std::fs::read_dir(&shelf).unwrap().count(), 1);
    portray(&home, "ana", None).unwrap();
    assert!(all(&home).is_empty());
    assert_eq!(std::fs::read_dir(&shelf).unwrap().count(), 0);
}

#[test]
fn what_is_not_a_name_or_a_photo_is_refused_and_nothing_is_written() {
    let home = scratch("refused");
    assert!(present(&home, "ana", &"a".repeat(65)).is_err());
    assert!(present(&home, "ana", "two\nlines").is_err());
    assert!(present(&home, "", "Ana").is_err());
    assert!(portray(&home, "ana", Some((b"x", "gif"))).is_err());
    assert!(portray(&home, "ana", Some((&vec![0; 1024 * 1024 + 1], "png"))).is_err());
    assert!(all(&home).is_empty());
}

#[test]
fn removing_a_person_forgets_their_profile_too() {
    let home = scratch("removed");
    add(&home, "ana", Role::Viewer).unwrap();
    portray(&home, "ana", Some((b"one", "png"))).unwrap();
    present(&home, "ana", "Ana").unwrap();
    remove(&home, "ana").unwrap();
    assert!(all(&home).is_empty());
    assert!(forget(&home, "nobody").is_ok());
}

#[test]
fn a_person_keeps_an_email_of_their_own_until_they_clear_it_or_are_forgotten() {
    let home = scratch("mailed");
    mail(&home, "ana", " ana@example.com ").unwrap();
    assert_eq!(all(&home)[0].email, "ana@example.com");
    assert_eq!(all(&home)[0].name, "");
    present(&home, "ana", "Ana").unwrap();
    mail(&home, "ana", "").unwrap();
    assert_eq!(all(&home)[0].email, "");
    mail(&home, "ana", "ana@example.com").unwrap();
    forget(&home, "ana").unwrap();
    assert!(all(&home).is_empty());
}

#[test]
fn what_is_not_an_email_is_refused_and_the_one_kept_stays() {
    let home = scratch("unmailed");
    mail(&home, "ana", "ana@example.com").unwrap();
    assert!(mail(&home, "ana", "not an email").is_err());
    assert!(mail(&home, "", "ana@example.com").is_err());
    assert_eq!(all(&home)[0].email, "ana@example.com");
}

#[test]
fn a_person_keeps_the_language_they_chose_and_only_a_code_is_kept() {
    let home = scratch("language");
    speak(&home, "sso:x1", "pt").unwrap();
    speak(&home, "owner", "fr").unwrap();
    let kept = all(&home);
    let kept: Vec<_> = kept
        .iter()
        .map(|each| (each.id.as_str(), each.language.as_str()))
        .collect();
    assert_eq!(kept, [("sso:x1", "pt"), ("owner", "fr")]);
    present(&home, "sso:x1", "Ana").unwrap();
    assert_eq!(all(&home)[0].language, "pt");
    for wrong in ["", "portuguese", "p1", "../x", "PT"] {
        assert!(speak(&home, "owner", wrong).is_err(), "{wrong}");
    }
    assert_eq!(all(&home)[1].language, "fr");
}

use super::Roll;
use access::{Admitted, People, Principal, Role};
use std::sync::Arc;
use std::time::Duration;
use web::Door;

fn roll(name: &str) -> Roll {
    let home = std::env::temp_dir().join(format!("cli-roll-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let door = Door::new(Arc::new(remote::people::Keyed { home: home.clone() }));
    Roll::at(&home, door)
}

#[test]
fn the_page_manages_the_same_people_the_terminal_adds() {
    let roll = roll("same");
    remote::people::add(&roll.home, "boss", Role::Admin).unwrap();
    let key = roll.invite("ana", Role::Viewer).unwrap();
    assert!(remote::files::is_key(&key));
    roll.assign("ana", Role::Operator).unwrap();
    roll.admit("ana", false).unwrap();
    let ana = roll
        .all()
        .into_iter()
        .find(|each| each.name == "ana")
        .unwrap();
    assert_eq!(
        (ana.role, ana.active, ana.password, ana.passkeys),
        (Role::Operator, false, true, 0)
    );
    let listed = remote::people::all(&roll.home);
    assert!(listed.iter().any(|each| each.name == "ana" && each.off));
}

#[test]
fn nobody_is_invited_as_owner_and_the_last_administrator_stays() {
    let roll = roll("refused");
    assert!(roll.invite("ana", Role::Owner).is_err());
    roll.invite("ana", Role::Admin).unwrap();
    assert!(roll.admit("ana", false).is_err());
    assert!(roll.assign("ana", Role::Viewer).is_err());
    assert!(roll.all()[0].active);
}

#[test]
fn the_page_keeps_each_person_s_name_and_photo_where_the_people_live() {
    let roll = roll("profile");
    roll.present("sso:x1", "Ana").unwrap();
    roll.portray("sso:x1", Some((b"png", "png"))).unwrap();
    let kept = roll.profiles();
    assert_eq!(
        (kept[0].id.as_str(), kept[0].name.as_str()),
        ("sso:x1", "Ana")
    );
    assert_eq!(roll.photo("sso:x1").unwrap(), b"png");
    assert!(roll.home.join("remote/profiles.json").exists());
}

#[test]
fn whoever_loses_access_has_every_entry_ended_and_restoring_brings_none_back() {
    let roll = roll("closed");
    remote::people::add(&roll.home, "boss", Role::Admin).unwrap();
    let key = roll.invite("ana", Role::Viewer).unwrap();
    let ana = roll.door.enter(&key).unwrap().unwrap();
    let company = |id: &str| {
        let principal = Principal {
            id: id.to_string(),
            name: "bia@acme.com".to_string(),
            role: Role::Operator,
        };
        let lasts = Duration::from_secs(60);
        roll.door.admit(Admitted { principal, lasts }).unwrap()
    };
    let (bia, cid) = (company("sso:1"), company("sso:2"));
    roll.admit("ana", false).unwrap();
    roll.admit("sso:1", false).unwrap();
    assert_eq!(roll.barred(), ["sso:1"]);
    roll.admit("ana", true).unwrap();
    roll.admit("sso:1", true).unwrap();
    assert!(roll.barred().is_empty());
    assert_eq!(
        (roll.door.inside(&ana), roll.door.inside(&bia)),
        (None, None)
    );
    assert!(roll.door.inside(&cid).is_some());
}

#[test]
fn a_deleted_person_is_signed_out_and_the_last_administrator_is_never_deleted() {
    let roll = roll("deleted");
    remote::people::add(&roll.home, "boss", Role::Admin).unwrap();
    let key = roll.invite("ana", Role::Operator).unwrap();
    roll.present("ana", "Ana").unwrap();
    let entry = roll.door.enter(&key).unwrap().unwrap();
    assert!(roll.door.inside(&entry).is_some());
    roll.remove("ana").unwrap();
    assert!(roll.door.inside(&entry).is_none());
    assert!(roll.door.enter(&key).unwrap().is_none());
    assert!(roll.profiles().iter().all(|each| each.name.is_empty()));
    assert!(roll.remove("boss").is_err());
    let left: Vec<String> = roll.all().into_iter().map(|each| each.name).collect();
    assert_eq!(left, ["boss"]);
    assert!(roll.all()[0].active);
}

use super::projects;
use remote::people;
use std::path::Path;

#[test]
fn the_server_s_default_folder_never_holds_the_program_s_own_one() {
    let base = std::env::temp_dir().join(format!("served-projects-{}", std::process::id()));
    let home = base.join(sys::brand::home());
    let made = projects(&home, Some(base.to_string_lossy().into_owned())).unwrap();
    assert_eq!(Path::new(&made), base.join("projects"));
    assert!(Path::new(&made).is_dir());
    assert!(!home.starts_with(&made));
    let alone = projects(&home, None).unwrap();
    assert_eq!(Path::new(&alone), base.join("projects"));
    let inside = base.join("projects").join(sys::brand::home());
    let refused = projects(&inside, Some(base.to_string_lossy().into_owned()));
    assert!(refused.is_err_and(|reason| reason.contains("server.folders")));
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_directory_turned_on_after_the_daemon_started_holds_at_the_door() {
    let home = std::env::temp_dir().join(format!("cli-served-scim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let served = super::Served::new(&home.to_string_lossy());
    let entry = served
        .door
        .admit(access::Admitted {
            principal: access::Principal {
                id: "sso:42".to_string(),
                name: "ana@acme.com".to_string(),
                role: access::Role::Operator,
            },
            lasts: std::time::Duration::from_secs(60),
        })
        .unwrap();
    assert!(served.door.inside(&entry).is_some());
    let user = json::parse(r#"{"server":{"scim":"CLI_SERVED_SCIM_NEVER_SET"}}"#).unwrap();
    assert!(served.provisioned(&user).is_err());
    assert!(served.door.inside(&entry).is_none());
    let _ = std::fs::remove_dir_all(&home);
}

fn entered(door: &web::Door, credential: &str) -> String {
    let entry = door.enter(credential).unwrap().unwrap();
    assert!(door.stay(&entry));
    entry
}

#[test]
fn a_lasting_entry_ends_at_once_with_the_password_the_key_the_role_or_the_person_behind_it() {
    let home = std::env::temp_dir().join(format!("cli-served-lasting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let served = super::Served::new(&home.to_string_lossy());
    let door = &served.door;
    let key = people::add(&home, "ana", access::Role::Operator).unwrap();
    people::password(&home, "ana", None, "first long password").unwrap();
    let signed = |password: &str| door.sign_in("ana", password).unwrap();
    let old = signed("first long password").unwrap();
    assert!(door.stay(&old));
    people::assign(&home, "ana", access::Role::Viewer).unwrap();
    assert_eq!(door.inside(&old).unwrap().role, access::Role::Viewer);
    people::password(&home, "ana", None, "second long password").unwrap();
    assert!(!door.stay(&old) && door.inside(&old).is_none());
    let new = signed("second long password").unwrap();
    people::admit(&home, "ana", false).unwrap();
    assert!(!door.stay(&new));
    people::admit(&home, "ana", true).unwrap();
    assert!(door.inside(&new).is_none());
    let keyed = people::Keyed { home: home.clone() };
    let passkey = access::Passkey {
        id: "phone".to_string(),
        name: "phone".to_string(),
        key: vec![1; 64],
        count: 0,
        added: 1,
        used: 0,
    };
    access::Passkeys::keep(&keyed, "ana", passkey).unwrap();
    let credential = access::Passkeys::used(&keyed, "phone", 1, 2).unwrap();
    let by_passkey = entered(door, &credential);
    access::Passkeys::forget(&keyed, "ana", "phone").unwrap();
    assert!(!door.stay(&by_passkey) && door.inside(&by_passkey).is_none());
    let by_key = entered(door, &key);
    people::remove(&home, "ana").unwrap();
    assert!(!door.stay(&by_key) && door.inside(&by_key).is_none());
    people::add(&home, "ana", access::Role::Operator).unwrap();
    assert!(door.inside(&by_key).is_none());
    let _ = std::fs::remove_dir_all(&home);
}

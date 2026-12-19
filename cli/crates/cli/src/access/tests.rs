use super::{Asked, asked, told};
use access::Role;

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_access_subcommand_lists_adds_and_removes_people() {
    assert_eq!(asked(&words("access")), Ok(Some(Asked::List)));
    let added = Asked::Add("ana".to_string(), Role::Viewer);
    assert_eq!(asked(&words("access add ana viewer")), Ok(Some(added)));
    let removed = Asked::Remove("ana".to_string());
    assert_eq!(asked(&words("access remove ana")), Ok(Some(removed)));
    let password = |role| Ok(Some(Asked::Password("ana".to_string(), role)));
    assert_eq!(asked(&words("access password ana")), password(None));
    let admin = password(Some(Role::Admin));
    assert_eq!(asked(&words("access password ana admin")), admin);
    assert!(asked(&words("access password ana owner")).is_err());
    let ana = || "ana".to_string();
    let listed = Asked::Passkeys(ana());
    assert_eq!(asked(&words("access passkeys ana")), Ok(Some(listed)));
    let gone = |text: &str, passkey: Option<&str>| {
        let wanted = Asked::NoPasskey(ana(), passkey.map(str::to_string));
        assert_eq!(asked(&words(text)), Ok(Some(wanted)));
    };
    gone("access passkeys ana remove all", None);
    gone("access passkeys ana remove Mac 2", Some("Mac 2"));
    assert!(asked(&words("access passkeys ana remove")).is_err());
    assert_eq!(asked(&words("-p access")), Ok(None));
    for wrong in ["access add ana", "access add ana owner", "access open"] {
        assert!(asked(&words(wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn the_key_is_shown_once_and_the_list_never_holds_it() {
    let home = std::env::temp_dir().join(format!("cli-access-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    assert!(told(&Asked::List, &home).unwrap().contains("Only you"));
    let said = told(&Asked::Add("ana".to_string(), Role::Viewer), &home).unwrap();
    let key = said.rsplit(' ').next().unwrap();
    assert!(remote::files::is_key(key));
    assert_eq!(told(&Asked::List, &home).unwrap(), "ana  viewer");
    told(&Asked::Remove("ana".to_string()), &home).unwrap();
    assert!(told(&Asked::List, &home).unwrap().contains("Only you"));
}

#[test]
fn the_list_tells_who_has_passkeys_and_they_can_be_taken_away() {
    let home = std::env::temp_dir().join(format!("cli-passkeys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    told(&Asked::Add("ana".to_string(), Role::Viewer), &home).unwrap();
    let ana = Asked::Passkeys("ana".to_string());
    assert!(told(&ana, &home).unwrap().contains("no passkeys"));
    let people = remote::people::Keyed { home: home.clone() };
    let passkey = access::Passkey {
        id: "one".to_string(),
        key: vec![4; 65],
        name: "Mac".to_string(),
        count: 0,
        added: 1,
        used: 0,
    };
    access::Passkeys::keep(&people, "ana", passkey).unwrap();
    assert_eq!(
        told(&Asked::List, &home).unwrap(),
        "ana  viewer  passkeys: 1"
    );
    assert_eq!(told(&ana, &home).unwrap(), "Mac");
    let wrong = Asked::NoPasskey("ana".to_string(), Some("Phone".to_string()));
    assert!(told(&wrong, &home).is_err());
    told(&Asked::NoPasskey("ana".to_string(), None), &home).unwrap();
    assert_eq!(told(&Asked::List, &home).unwrap(), "ana  viewer");
    assert!(told(&Asked::Passkeys("eve".to_string()), &home).is_err());
}

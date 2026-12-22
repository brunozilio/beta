use super::projects;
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

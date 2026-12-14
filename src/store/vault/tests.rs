use super::JsonVault;
use sdk::ports::{Files, Vault};
use testkit::Memory;

#[test]
fn secrets_are_kept_by_name_in_grants_json_under_the_home_folder() {
    let files = Memory::default();
    let vault = JsonVault {
        files: &files,
        home: "/home".to_string(),
    };
    assert_eq!(vault.get("docs"), Ok(None));
    let secret = json::parse(r#"{"access":"a"}"#).unwrap();
    vault.put("docs", Some(&secret)).unwrap();
    vault.put("wiki", Some(&secret)).unwrap();
    assert_eq!(vault.get("docs"), Ok(Some(secret.clone())));
    assert!(
        files
            .read("/home/grants.json")
            .unwrap()
            .contains("\"wiki\"")
    );
    vault.put("docs", None).unwrap();
    assert_eq!(vault.get("docs"), Ok(None));
    assert_eq!(vault.get("wiki"), Ok(Some(secret)));
}

#[test]
fn a_broken_grants_file_says_to_delete_it_and_sign_in_again() {
    let files = Memory::default();
    files.write("/home/grants.json", "{").unwrap();
    let vault = JsonVault {
        files: &files,
        home: "/home".to_string(),
    };
    assert!(vault.get("docs").unwrap_err().contains("sign in again"));
}

#[test]
fn two_sessions_that_keep_a_secret_together_both_find_it_kept() {
    let files = Memory::default();
    std::thread::scope(|scope| {
        for number in 0..8 {
            let files = &files;
            scope.spawn(move || {
                let vault = JsonVault {
                    files,
                    home: "/home".to_string(),
                };
                let secret = json::parse(&format!(r#"{{"access":"a{number}"}}"#)).unwrap();
                vault
                    .put(&format!("provider{number}"), Some(&secret))
                    .unwrap();
            });
        }
    });
    let vault = JsonVault {
        files: &files,
        home: "/home".to_string(),
    };
    for number in 0..8 {
        assert!(vault.get(&format!("provider{number}")).unwrap().is_some());
    }
    assert!(!files.exists("/home/grants.json.lock"));
}

#[test]
fn a_secret_is_merged_into_what_another_session_wrote_meanwhile() {
    let files = Memory::default();
    let first = JsonVault {
        files: &files,
        home: "/home".to_string(),
    };
    let second = JsonVault {
        files: &files,
        home: "/home".to_string(),
    };
    let secret = json::parse(r#"{"access":"a"}"#).unwrap();
    assert_eq!(first.get("docs"), Ok(None));
    second.put("wiki", Some(&secret)).unwrap();
    first.put("docs", Some(&secret)).unwrap();
    assert!(first.get("wiki").unwrap().is_some());
    assert!(first.get("docs").unwrap().is_some());
}

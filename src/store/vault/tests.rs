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

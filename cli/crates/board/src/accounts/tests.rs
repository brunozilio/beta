use super::Accounts;
use crate::testing::{Scratch, programs};
use std::fs;
use std::os::unix::fs::PermissionsExt;

const PROGRAM: &str = r##"#!/bin/sh
echo x >> asked
env | grep _PERSON= > person
[ "$2" = bad ] && { echo no home >&2; exit 1; }
echo '{"accounts":[{"id":"'$2'"}],"catalog":[{"name":"figma","label":"Figma","mark":"M0 0z"}],"roles":[{"name":"main"}],"models":["a:one"]}'
"##;

#[test]
fn the_accounts_are_read_from_the_program_once_a_minute_for_each_language() {
    let home = Scratch::new("accounts");
    home.write("agent", PROGRAM);
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let accounts = Accounts::new(&program, programs());
    for _ in 0..2 {
        let read = accounts.read(&home.0, "pt", None).unwrap();
        assert_eq!(
            read.to_json(),
            r#"{"accounts":[{"id":"pt"}],"tools":[],"catalog":[{"name":"figma","label":"Figma","mark":"M0 0z"}],"roles":[{"name":"main"}],"models":["a:one"]}"#
        );
    }
    assert_eq!(home.read("asked"), "x\n");
    let ana = Some(("ana", r#"{"folder":"/a"}"#));
    accounts.read(&home.0, "pt", ana).unwrap();
    assert!(home.read("person").contains(r#"{"folder":"/a"}"#));
    accounts.forget("ana");
    accounts.read(&home.0, "pt", ana).unwrap();
    assert_eq!(home.read("asked"), "x\nx\nx\n");
    let problem = accounts.read(&home.0, "bad", None).unwrap_err();
    assert_eq!(problem, "cannot read the accounts: no home");
}

#[test]
fn the_model_that_runs_on_the_computer_is_offered_only_in_the_terminal() {
    let home = Scratch::new("accounts-local");
    let told = r#"{"accounts":[{"id":"claude"},{"id":"local"},{"id":"kiro"}]}"#;
    home.write("agent", &format!("#!/bin/sh\necho '{told}'\n"));
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let read = Accounts::new(&program, programs())
        .read(&home.0, "en", None)
        .unwrap();
    assert_eq!(
        read.to_json(),
        r#"{"accounts":[{"id":"claude"},{"id":"kiro"}],"tools":[],"catalog":[],"roles":[],"models":[]}"#
    );
}

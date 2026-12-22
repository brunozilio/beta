use super::Accounts;
use crate::testing::{Scratch, programs};
use crate::value::{list, text};
use std::fs;
use std::os::unix::fs::PermissionsExt;

const FULL: (&str, bool) = ("pt", false);

const PROGRAM: &str = r##"#!/bin/sh
echo x >> asked
env | grep _PERSON= > person
[ "$2" = bad ] && { echo no home >&2; exit 1; }
echo '{"accounts":[{"id":"'$2'"}],"catalog":[{"name":"figma","label":"Figma","mark":"M0 0z"}]}'
"##;

#[test]
fn the_accounts_are_read_from_the_program_once_a_minute_for_each_language() {
    let home = Scratch::new("accounts");
    home.write("agent", PROGRAM);
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let accounts = Accounts::new(&program, programs());
    for _ in 0..2 {
        let read = accounts.read(&home.0, FULL, None).unwrap();
        assert_eq!(
            read.to_json(),
            r#"{"accounts":[{"id":"pt"}],"tools":[],"catalog":[{"name":"figma","label":"Figma","mark":"M0 0z"}]}"#
        );
    }
    assert_eq!(home.read("asked"), "x\n");
    let ana = Some(("ana", r#"{"folder":"/a"}"#));
    accounts.read(&home.0, FULL, ana).unwrap();
    assert!(home.read("person").contains(r#"{"folder":"/a"}"#));
    accounts.forget("ana");
    accounts.read(&home.0, FULL, ana).unwrap();
    assert_eq!(home.read("asked"), "x\nx\nx\n");
    let problem = accounts.read(&home.0, ("bad", false), None).unwrap_err();
    assert_eq!(problem, "cannot read the accounts: no home");
}

#[test]
fn the_accounts_only_listed_are_kept_apart_from_the_ones_read_whole() {
    let home = Scratch::new("accounts-listed");
    home.write(
        "agent",
        "#!/bin/sh\necho x >> asked\necho '{\"accounts\":[{\"id\":\"'${3:-whole}'\"}]}'\n",
    );
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let accounts = Accounts::new(&program, programs());
    let first = |wanted| {
        let read = accounts.read(&home.0, wanted, None).unwrap();
        text(&list(&read, "accounts")[0], "id").to_string()
    };
    for _ in 0..2 {
        assert_eq!(first(("pt", true)), "listed");
        assert_eq!(first(FULL), "whole");
    }
    assert_eq!(home.read("asked"), "x\nx\n");
    accounts.forget("");
    assert_eq!(first(("pt", true)), "listed");
    assert_eq!(home.read("asked"), "x\nx\nx\n");
}

#[test]
fn the_model_that_runs_on_the_computer_is_offered_only_in_the_terminal() {
    let home = Scratch::new("accounts-local");
    let told = r#"{"accounts":[{"id":"claude"},{"id":"local"},{"id":"kiro"}]}"#;
    home.write("agent", &format!("#!/bin/sh\necho '{told}'\n"));
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let read = Accounts::new(&program, programs())
        .read(&home.0, ("en", false), None)
        .unwrap();
    assert_eq!(
        read.to_json(),
        r#"{"accounts":[{"id":"claude"},{"id":"kiro"}],"tools":[],"catalog":[]}"#
    );
}

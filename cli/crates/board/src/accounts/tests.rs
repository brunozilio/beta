use super::Accounts;
use crate::testing::{Scratch, programs};
use std::fs;
use std::os::unix::fs::PermissionsExt;

const PROGRAM: &str = r##"#!/bin/sh
echo x >> asked
[ "$2" = bad ] && { echo no home >&2; exit 1; }
echo '{"accounts":[{"id":"'$2'"}]}'
"##;

#[test]
fn the_accounts_are_read_from_the_program_once_a_minute_for_each_language() {
    let home = Scratch::new("accounts");
    home.write("agent", PROGRAM);
    let program = home.0.join("agent");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let accounts = Accounts::new(&program, programs());
    for _ in 0..2 {
        let read = accounts.read(&home.0, "pt").unwrap();
        assert_eq!(read.to_json(), r#"{"accounts":[{"id":"pt"}]}"#);
    }
    assert_eq!(home.read("asked"), "x\n");
    let problem = accounts.read(&home.0, "bad").unwrap_err();
    assert_eq!(problem, "cannot read the accounts: no home");
}

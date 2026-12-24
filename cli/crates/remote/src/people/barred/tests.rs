use super::{admit, all, holds};
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_barred_account_stays_barred_once_until_it_is_let_in_again() {
    let home = std::env::temp_dir().join(format!("remote-barred-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    assert!(all(&home).is_empty());
    admit(&home, "sso:1", false).unwrap();
    admit(&home, "sso:1", false).unwrap();
    admit(&home, "sso:2", false).unwrap();
    assert_eq!(all(&home), ["sso:1", "sso:2"]);
    assert!(holds(&home, "sso:1") && !holds(&home, "sso:"));
    let kept = std::fs::metadata(home.join("remote/barred.json")).unwrap();
    assert_eq!(kept.permissions().mode() & 0o777, 0o600);
    admit(&home, "sso:1", true).unwrap();
    assert_eq!(all(&home), ["sso:2"]);
    let _ = std::fs::remove_dir_all(&home);
}

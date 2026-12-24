use super::{Kept, standing};
use access::{Principal, Role};
use scim::{Directory, User};
use std::sync::Arc;

fn user(name: &str, active: bool) -> User {
    User {
        id: "u1".to_string(),
        outside: "42".to_string(),
        name: name.to_string(),
        shown: String::new(),
        active,
    }
}

fn signed(id: &str, name: &str) -> Principal {
    Principal {
        id: id.to_string(),
        name: name.to_string(),
        role: Role::Operator,
    }
}

#[test]
fn whoever_signs_in_must_be_in_the_directory_and_active() {
    let home = std::env::temp_dir().join(format!("cli-directory-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let kept = Arc::new(Kept::new(home));
    let stands = standing(Arc::clone(&kept));
    let (ana, by_id) = (signed("sso:7", "ANA@acme.com"), signed("sso:42", "Ana"));
    assert!(stands(&ana));
    kept.enforce(true);
    assert!(!stands(&ana));
    kept.put(user("ana@acme.com", true)).unwrap();
    assert!(stands(&ana) && stands(&by_id));
    assert!(!stands(&signed("sso:8", "bia@acme.com")));
    kept.put(user("ana@acme.com", false)).unwrap();
    assert_eq!(kept.all().len(), 1);
    assert!(!stands(&ana));
    assert!(stands(&Principal::owner()) && stands(&signed("key", "key")));
    kept.remove("u1").unwrap();
    assert!(kept.all().is_empty());
}

#[test]
fn a_disabled_record_of_the_same_subject_wins_over_a_colleague_s_name() {
    let home = std::env::temp_dir().join(format!("cli-directory-own-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let kept = Arc::new(Kept::new(home.clone()));
    kept.enforce(true);
    let stands = standing(Arc::clone(&kept));
    kept.put(user("ana@acme.com", false)).unwrap();
    let bia = User {
        id: "u2".to_string(),
        outside: "99".to_string(),
        ..user("bia@acme.com", true)
    };
    kept.put(bia).unwrap();
    assert!(!stands(&signed("sso:42", "bia@acme.com")));
    assert!(stands(&signed("sso:7", "bia@acme.com")));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_barred_account_does_not_stand_with_or_without_a_directory() {
    let home = std::env::temp_dir().join(format!("cli-directory-barred-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let kept = Arc::new(Kept::new(home.clone()));
    let stands = standing(Arc::clone(&kept));
    let ana = signed("sso:42", "ana@acme.com");
    remote::people::barred::admit(&home, "sso:42", false).unwrap();
    assert!(!stands(&ana) && stands(&signed("sso:7", "ana@acme.com")));
    kept.enforce(true);
    kept.put(user("ana@acme.com", true)).unwrap();
    assert!(!stands(&ana));
    remote::people::barred::admit(&home, "sso:42", true).unwrap();
    assert!(stands(&ana));
    let _ = std::fs::remove_dir_all(&home);
}

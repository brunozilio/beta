use super::{Passkey, Permission, Principal, ROLES, Role};

const ALL: [Permission; 6] = [
    Permission::See,
    Permission::Approve,
    Permission::Drive,
    Permission::Start,
    Permission::End,
    Permission::Manage,
];

#[test]
fn a_viewer_only_sees_an_operator_works_and_an_admin_also_manages() {
    for permission in ALL {
        assert!(Principal::owner().may(permission));
        assert!(Role::Admin.allows(permission));
        assert_eq!(
            Role::Operator.allows(permission),
            permission != Permission::Manage
        );
        assert_eq!(
            Role::Viewer.allows(permission),
            permission == Permission::See
        );
    }
}

#[test]
fn a_role_is_known_by_its_name_alone() {
    for (name, role) in ROLES {
        assert_eq!(Role::named(name), Some(role));
        assert_eq!(role.name(), name);
    }
    assert_eq!(Role::named("root"), None);
    assert_eq!(Role::named("Owner"), None);
}

#[test]
fn an_approver_sees_and_approves_and_nothing_else() {
    let allowed: Vec<Permission> = ALL
        .into_iter()
        .filter(|permission| Role::Approver.allows(*permission))
        .collect();
    assert_eq!(allowed, [Permission::See, Permission::Approve]);
}

#[test]
fn a_counter_that_stands_still_or_goes_back_tells_a_copied_passkey() {
    let goes = |before: u32, now: u32| {
        let passkey = Passkey {
            id: "a".to_string(),
            key: Vec::new(),
            name: String::new(),
            count: before,
            added: 0,
            used: 0,
        };
        passkey.goes_on(now)
    };
    assert!(goes(0, 0) && goes(0, 1) && goes(5, 6));
    assert!(!goes(5, 5) && !goes(5, 4) && !goes(5, 0));
}

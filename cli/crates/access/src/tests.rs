use super::{Permission, Principal, ROLES, Role};

const ALL: [Permission; 4] = [
    Permission::See,
    Permission::Drive,
    Permission::Start,
    Permission::End,
];

#[test]
fn a_viewer_only_sees_and_the_others_do_everything() {
    for permission in ALL {
        assert!(Principal::owner().may(permission));
        assert!(Role::Operator.allows(permission));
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

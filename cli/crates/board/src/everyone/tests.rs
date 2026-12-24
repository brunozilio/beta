use super::offered;
use crate::roster::Known;
use access::{Member, Profile, Role};

fn member(name: &str, active: bool) -> Member {
    Member {
        name: name.to_string(),
        role: Role::Viewer,
        active,
        password: true,
        passkeys: 0,
    }
}

fn known(id: &str, name: &str) -> Known {
    Known {
        id: id.to_string(),
        name: name.to_string(),
    }
}

#[test]
fn everyone_active_who_can_sign_in_is_offered_by_the_name_they_chose() {
    let members = [
        member("ana", true),
        member("bia", true),
        member("cid", false),
    ];
    let met = vec![
        known("cid", "cid"),
        known("gone", "gone"),
        known("sso:x1", "zed@acme.com"),
        known("owner", "owner"),
        known("ana", "ana"),
    ];
    let profiles = [Profile {
        id: "sso:x1".to_string(),
        name: "Ada".to_string(),
        ..Profile::default()
    }];
    let found = offered(&members, met, &profiles);
    let ids: Vec<&str> = found.iter().map(|each| each.id.as_str()).collect();
    assert_eq!(ids, ["sso:x1", "ana", "bia", "owner"]);
    assert_eq!(found[0].name, "Ada");
}

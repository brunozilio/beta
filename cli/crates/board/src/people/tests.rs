use super::{Person, owner_of};
use crate::card::Card;
use crate::testing::parsed;
use crate::value::text;
use access::Role;

fn person(role: Role, alone: bool, id: &str) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone,
    }
}

#[test]
fn each_role_does_what_it_may() {
    let can = |role, route: &str| person(role, false, "ana").may(route);
    assert!(can(Role::Viewer, "GET /api/state"));
    for route in ["POST /api/cards/:id/answer", "POST /api/cards"] {
        assert!(!can(Role::Viewer, route));
    }
    assert!(can(Role::Approver, "POST /api/cards/:id/plan"));
    assert!(!can(Role::Approver, "POST /api/cards/:id/message"));
    assert!(can(Role::Operator, "POST /api/cards/:id/message"));
    for route in [
        "POST /api/console",
        "GET /api/folders",
        "PUT /api/permissions",
        "GET /api/spaces",
        "POST /api/projects",
        "PUT /api/projects/:id",
        "DELETE /api/projects/:id",
    ] {
        assert!(!can(Role::Operator, route) && can(Role::Admin, route));
    }
    assert!(can(Role::Owner, "POST /api/projects"));
}

#[test]
fn whoever_sees_only_their_own_tasks_takes_one_nobody_has_and_never_sees_another_s() {
    let (ana, bia) = (
        person(Role::Operator, true, "ana"),
        person(Role::Operator, true, "bia"),
    );
    let mut card = Card::blank("c", Vec::new());
    assert!(ana.sees(&card) && bia.sees(&card));
    assert!(ana.claims(&mut card, None));
    assert!(!bia.claims(&mut card, None) && !bia.claims(&mut card, Some("ana")));
    let cris = person(Role::Admin, false, "cris");
    assert!(!cris.claims(&mut card, None) && !cris.claims(&mut card, Some("bia")));
    assert_eq!(text(card.0.get("owner").unwrap(), "id"), "ana");
    assert!(!bia.sees(&card) && person(Role::Admin, false, "cris").sees(&card));
    assert_eq!(bia.told(&card.0), Some(parsed(r#"{"id":"c","gone":true}"#)));
    assert_eq!(ana.told(&card.0), Some(card.0.clone()));
    assert_eq!(ana.told(&parsed(r#"{"console":{}}"#)), None);
    let menu = parsed(r#"{"menu":{}}"#);
    assert_eq!(ana.told(&menu), Some(menu.clone()));
}

#[test]
fn an_approver_acts_on_a_task_nobody_has_without_taking_it() {
    let mut card = Card::blank("c", Vec::new());
    assert!(person(Role::Approver, false, "rui").claims(&mut card, None));
    assert_eq!(owner_of(&card), None);
    assert!(person(Role::Operator, false, "ana").claims(&mut card, None));
    let cris = person(Role::Admin, false, "cris");
    assert!(cris.claims(&mut card, Some("ana")));
    assert_eq!(owner_of(&card), Some("cris"));
}

use super::{changed, invited, listed};
use crate::lanes::tests::{asked, opened, task, who};
use crate::people::Person;
use crate::roster::Known;
use crate::testing::{Folk, Scratch, parsed};
use crate::value::{list, text};
use access::{People, Role};
use json::Value;

fn person(id: &str, role: Role) -> Person {
    Person {
        id: id.to_string(),
        name: id.to_string(),
        role,
        alone: false,
    }
}

fn folk() -> Folk {
    Folk::with(&[("ana", Role::Admin), ("bia", Role::Viewer)])
}

fn status(done: Result<(), crate::routes::Refused>) -> u16 {
    done.map_or_else(|refused| refused.0, |()| 200)
}

#[test]
fn the_list_holds_the_people_kept_those_signed_in_by_the_company_and_whoever_asks() {
    let folk = folk();
    let met = vec![
        Known {
            id: "sso:x1".to_string(),
            name: "cid@acme.com".to_string(),
        },
        Known {
            id: "bia".to_string(),
            name: "bia".to_string(),
        },
    ];
    folk.present("sso:x1", "Cid").unwrap();
    let shown = listed(&folk, &met, &person("owner", Role::Owner));
    let rows = list(&shown, "people");
    let names: Vec<&str> = rows.iter().map(|row| text(row, "name")).collect();
    assert_eq!(names, ["ana", "bia", "cid@acme.com", "owner"]);
    assert_eq!(text(&rows[0], "role"), "admin");
    assert_eq!(rows[0].get("active"), Some(&Value::Bool(true)));
    assert_eq!(list(&rows[0], "signs")[0].as_str(), Some("password"));
    assert_eq!(
        (text(&rows[2], "from"), rows[2].get("role")),
        ("sso", Some(&Value::Null))
    );
    assert_eq!(rows[2].get("active"), Some(&Value::Bool(true)));
    assert_eq!(rows[3].get("you"), Some(&Value::Bool(true)));
    assert_eq!(
        (text(&rows[2], "shown"), text(&rows[0], "shown")),
        ("Cid", "ana")
    );
    assert_eq!(text(&rows[0], "photo"), "");
    assert_eq!(text(&rows[3], "from"), "owner");
}

#[test]
fn an_administrator_changes_a_role_and_the_access_of_another() {
    let folk = folk();
    let ana = person("ana", Role::Admin);
    let body = parsed(r#"{"name":"bia","role":"operator"}"#);
    assert_eq!(status(changed((&folk, &[]), &ana, &body)), 200);
    assert_eq!(
        status(changed(
            (&folk, &[]),
            &ana,
            &parsed(r#"{"name":"bia","active":false}"#)
        )),
        200
    );
    let bia = folk
        .all()
        .into_iter()
        .find(|each| each.name == "bia")
        .unwrap();
    assert_eq!((bia.role, bia.active), (Role::Operator, false));
    assert_eq!(
        status(changed(
            (&folk, &[]),
            &ana,
            &parsed(r#"{"name":"bia","active":true}"#)
        )),
        200
    );
}

#[test]
fn nobody_changes_their_own_the_owner_or_the_role_of_a_company_account() {
    let folk = folk();
    let ana = person("ana", Role::Admin);
    let own = changed(
        (&folk, &[]),
        &ana,
        &parsed(r#"{"name":"ana","active":false}"#),
    );
    assert_eq!(status(own), 403);
    let met = [Known {
        id: "sso:x1".to_string(),
        name: "cid@acme.com".to_string(),
    }];
    let company = changed(
        (&folk, &met),
        &ana,
        &parsed(r#"{"name":"sso:x1","role":"viewer"}"#),
    );
    let why = company.unwrap_err();
    assert_eq!(why.0, 409);
    assert!(why.1.contains("company account"), "{}", why.1);
    assert_eq!(
        status(changed(
            (&folk, &[]),
            &ana,
            &parsed(r#"{"name":"owner","role":"viewer"}"#)
        )),
        409
    );
    assert_eq!(
        status(changed(
            (&folk, &[]),
            &ana,
            &parsed(r#"{"name":"zed","role":"viewer"}"#)
        )),
        404
    );
}

#[test]
fn the_last_active_administrator_is_refused_with_what_to_do() {
    let folk = folk();
    let owner = person("owner", Role::Owner);
    let refused = changed(
        (&folk, &[]),
        &owner,
        &parsed(r#"{"name":"ana","role":"viewer"}"#),
    );
    assert_eq!(status(refused), 409);
    assert_eq!(
        status(changed(
            (&folk, &[]),
            &owner,
            &parsed(r#"{"name":"ana","active":false}"#)
        )),
        409
    );
    assert_eq!(folk.all()[0].role, Role::Admin);
}

#[test]
fn wrong_input_is_refused_before_anything_changes() {
    let folk = folk();
    let ana = person("ana", Role::Admin);
    let long = format!(r#"{{"name":"{}","role":"viewer"}}"#, "x".repeat(65));
    for body in [
        r#"{"name":"bia","role":"owner"}"#,
        r#"{"name":"bia","role":"chief"}"#,
        r#"{"name":"bia","active":"no"}"#,
        r#"{"name":"bia","role":"admin","active":false}"#,
        r#"{"name":"bia"}"#,
        r#"{"role":"viewer"}"#,
        long.as_str(),
    ] {
        assert_eq!(
            status(changed((&folk, &[]), &ana, &parsed(body))),
            400,
            "{body}"
        );
    }
    assert_eq!(folk.all()[1].role, Role::Viewer);
}

#[test]
fn an_invitation_gives_the_key_once_and_takes_only_a_role_people_may_have() {
    let folk = folk();
    let made = invited(&folk, &parsed(r#"{"name":"cid","role":"approver"}"#))
        .ok()
        .unwrap();
    assert_eq!((text(&made, "name"), text(&made, "key").len()), ("cid", 32));
    assert_eq!(folk.all()[2].role, Role::Approver);
    let again = invited(&folk, &parsed(r#"{"name":"cid","role":"viewer"}"#));
    let again = again.err().unwrap();
    assert_eq!((again.0, again.1.as_str()), (409, "cid already has access"));
    let reserved = invited(&folk, &parsed(r#"{"name":"owner","role":"viewer"}"#));
    assert_eq!(reserved.err().unwrap().0, 409);
    assert_eq!(folk.all().len(), 3);
    let owner = invited(&folk, &parsed(r#"{"name":"dan","role":"owner"}"#));
    assert_eq!(owner.err().unwrap().0, 400);
}

#[test]
fn a_company_account_met_here_loses_its_access_and_gets_it_back_but_never_by_itself() {
    let folk = folk();
    let id = format!("sso:{}", "x".repeat(150));
    let met = [Known {
        id: id.clone(),
        name: "cid@acme.com".to_string(),
    }];
    let ana = person("ana", Role::Admin);
    let turn = |me: &Person, id: &str, on: bool| {
        let body = parsed(&format!(r#"{{"name":"{id}","active":{on}}}"#));
        status(changed((&folk, &met), me, &body))
    };
    let active = || {
        let shown = listed(&folk, &met, &ana);
        list(&shown, "people")[2].get("active").cloned()
    };
    assert_eq!(turn(&ana, "sso:unknown", false), 404);
    assert_eq!(turn(&person(&id, Role::Admin), &id, false), 403);
    assert!(folk.barred().is_empty());
    assert_eq!(turn(&ana, &id, false), 200);
    assert_eq!(folk.barred(), [id.as_str()]);
    assert_eq!(active(), Some(Value::Bool(false)));
    assert_eq!(turn(&ana, &id, true), 200);
    assert_eq!(active(), Some(Value::Bool(true)));
}

#[test]
fn a_deleted_person_leaves_the_list_and_a_blocked_company_account_stays_blocked() {
    let folder = Scratch::new("members-delete");
    let board = opened(&folder);
    let ana = who("ana", Role::Admin);
    let cid = who("sso:x1", Role::Operator);
    board.flow.roster.meet(&cid);
    let delete = |id: &str| {
        let body = format!(r#"{{"name":"{id}"}}"#);
        asked(&board, &ana, ("DELETE /api/people", &body))
    };
    let names = |told: &Value| -> Vec<String> {
        let rows = list(told, "people").iter();
        rows.map(|row| text(row, "id").to_string()).collect()
    };
    let task = task(&board, "hold");
    assert_eq!(delete("ana").0, 403);
    assert_eq!(delete("owner").0, 409);
    assert_eq!(delete("nobody").0, 404);
    let block = r#"{"name":"sso:x1","active":false}"#;
    assert_eq!(asked(&board, &ana, ("PUT /api/people", block)).0, 200);
    let (status, told) = delete("sso:x1");
    assert_eq!(status, 200);
    assert!(!names(&told).contains(&"sso:x1".to_string()));
    assert_eq!(board.people.barred(), ["sso:x1"]);
    let back = r#"{"name":"sso:x1","active":true}"#;
    assert_eq!(asked(&board, &ana, ("PUT /api/people", back)).0, 200);
    assert!(board.people.barred().is_empty());
    assert!(board.flow.store.get(&task).is_some());
    let operator = who("bia", Role::Operator);
    let body = r#"{"name":"ana"}"#;
    assert_eq!(
        asked(&board, &operator, ("DELETE /api/people", body)).0,
        403
    );
}

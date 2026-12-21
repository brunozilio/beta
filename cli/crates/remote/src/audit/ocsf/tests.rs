use super::{Fact, event};
use crate::audit::kinds::Class;
use json::Value;

type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Class, &'a [&'a str]);

const BASE: [&str; 7] = [
    "activity_id",
    "category_uid",
    "class_uid",
    "metadata",
    "severity_id",
    "time",
    "type_uid",
];

fn fact<'a>(did: &'a str, fields: &'a [(&'a str, &'a str)]) -> Fact<'a> {
    Fact {
        at_ms: 1_700_000_000_000,
        id: "ana",
        name: "Ana",
        role: "operator",
        via: "web",
        did,
        fields,
    }
}

fn holds(value: &Value, path: &str) -> bool {
    let mut at = Some(value);
    for key in path.split('.') {
        at = at.and_then(|value| value.get(key));
    }
    at.is_some_and(|found| *found != Value::Null)
}

#[test]
fn every_record_carries_the_base_attributes_and_its_class_s_required_ones() {
    let cases: [Case; 6] = [
        ("enter refused", &[], Class::Authentication, &["user"]),
        (
            "access role",
            &[("person", "bia"), ("as", "admin")],
            Class::UserManagement,
            &["user.name", "iam_roles"],
        ),
        (
            "permissions change",
            &[],
            Class::RoleManagement,
            &["iam_role.name"],
        ),
        (
            "project change",
            &[("project", "p1")],
            Class::EntityManagement,
            &["entity.uid", "entity.type"],
        ),
        (
            "github connect",
            &[],
            Class::EntityManagement,
            &["entity.name"],
        ),
        (
            "task move",
            &[("task", "t1"), ("column", "Done")],
            Class::ApiActivity,
            &["actor.user", "api.operation", "src_endpoint.name"],
        ),
    ];
    for (did, fields, class, own) in cases {
        let (found, body) = event(&fact(did, fields));
        assert_eq!(found, class, "{did}");
        for path in BASE.iter().chain(own) {
            assert!(holds(&body, path), "{did}: {path} in {}", body.to_json());
        }
        assert!(holds(&body, "metadata.version") && holds(&body, "metadata.product.name"));
        let type_uid = body.get("type_uid").and_then(Value::as_f64).unwrap();
        let class_uid = body.get("class_uid").and_then(Value::as_f64).unwrap();
        let activity = body.get("activity_id").and_then(Value::as_f64).unwrap();
        assert_eq!(type_uid, class_uid * 100.0 + activity);
    }
}

#[test]
fn a_refused_sign_in_without_a_name_is_an_unknown_user_and_a_failure() {
    let nobody = Fact {
        id: "",
        name: "",
        role: "",
        ..fact("enter refused", &[])
    };
    let (_, body) = event(&nobody);
    assert_eq!(body.get("status_id").and_then(Value::as_f64), Some(2.0));
    assert_eq!(body.get("severity_id").and_then(Value::as_f64), Some(3.0));
    let user = body.get("user").unwrap().to_json();
    assert_eq!(user, r#"{"type_id":0,"type":"Unknown","name":"unknown"}"#);
}

#[test]
fn the_program_itself_acting_is_a_system_user_and_its_fields_stay_unmapped() {
    let itself = Fact {
        id: "agent",
        name: "agent",
        ..fact("tool", &[("tool", "Bash"), ("session", "s1")])
    };
    let (_, body) = event(&itself);
    let actor = body.get("actor").unwrap();
    assert_eq!(
        actor
            .get("user")
            .unwrap()
            .get("type")
            .and_then(Value::as_str),
        Some("System")
    );
    assert_eq!(actor.get("session").unwrap().to_json(), r#"{"uid":"s1"}"#);
    assert_eq!(
        body.get("unmapped").unwrap().to_json(),
        r#"{"tool":"Bash"}"#
    );
}

#[test]
fn an_entity_the_act_does_not_name_is_the_service_or_the_kind_it_acts_on() {
    let (_, service) = event(&fact("github connect", &[]));
    let service = service.get("entity").unwrap().to_json();
    assert_eq!(service, r#"{"type":"connector","name":"github"}"#);
    let (_, failed) = event(&fact("project create failed", &[]));
    let failed = failed.get("entity").unwrap().to_json();
    assert_eq!(failed, r#"{"type":"project","name":"project create"}"#);
}

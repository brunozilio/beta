use super::{Class, Outcome, classify, outcome};

type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Class, u32);

#[test]
fn each_kind_of_act_maps_to_its_ocsf_class_and_activity() {
    let cases: [Case; 27] = [
        ("enter", &[], Class::Authentication, 1),
        ("enter with a passkey", &[], Class::Authentication, 1),
        ("passkey", &[], Class::Authentication, 1),
        ("connect", &[], Class::Authentication, 1),
        ("leave", &[], Class::Authentication, 2),
        ("leave others", &[], Class::Authentication, 2),
        ("disconnect", &[], Class::Authentication, 2),
        ("access add", &[("person", "ana")], Class::UserManagement, 1),
        ("access on", &[], Class::UserManagement, 4),
        ("access off", &[], Class::UserManagement, 5),
        ("access role", &[], Class::UserManagement, 16),
        ("passkey added", &[], Class::UserManagement, 12),
        ("profile email", &[], Class::UserManagement, 2),
        ("directory POST /Users 201", &[], Class::UserManagement, 1),
        (
            "directory DELETE /Users/9 204",
            &[],
            Class::UserManagement,
            3,
        ),
        (
            "directory PATCH /Groups/7 200",
            &[],
            Class::EntityManagement,
            3,
        ),
        ("permissions change", &[], Class::RoleManagement, 2),
        ("project create", &[], Class::EntityManagement, 1),
        (
            "connect",
            &[("connector", "tracker")],
            Class::EntityManagement,
            8,
        ),
        (
            "disconnect",
            &[("provider", "claude")],
            Class::EntityManagement,
            9,
        ),
        (
            "setting",
            &[("setting", "model")],
            Class::EntityManagement,
            3,
        ),
        ("watch remove", &[], Class::EntityManagement, 4),
        ("task create", &[], Class::ApiActivity, 1),
        ("task move", &[], Class::ApiActivity, 3),
        ("queue remove", &[], Class::ApiActivity, 4),
        ("look", &[], Class::ApiActivity, 2),
        ("approve", &[("tool", "Bash")], Class::ApiActivity, 99),
    ];
    for (act, fields, class, activity) in cases {
        assert_eq!(classify(act, fields), (class, activity), "{act}");
    }
}

#[test]
fn the_company_sign_in_and_the_review_threads_map_to_their_own_activities() {
    let cases: [Case; 6] = [
        ("sign-in change", &[], Class::EntityManagement, 3),
        ("directory token", &[], Class::EntityManagement, 3),
        ("sign-in test", &[], Class::ApiActivity, 2),
        ("thread open", &[], Class::ApiActivity, 1),
        ("thread resolve", &[], Class::ApiActivity, 3),
        ("review request changes", &[], Class::ApiActivity, 1),
    ];
    for (act, fields, class, activity) in cases {
        assert_eq!(classify(act, fields), (class, activity), "{act}");
    }
}

#[test]
fn the_outcome_is_read_from_the_end_of_the_act_or_a_directory_status() {
    assert_eq!(outcome("enter refused"), ("enter", Outcome::Refused));
    assert_eq!(outcome("run failed"), ("run", Outcome::Failed));
    assert_eq!(outcome("task create"), ("task create", Outcome::Done));
    let missing = "directory DELETE /Users/9 404";
    assert_eq!(outcome(missing), (missing, Outcome::Failed));
}

#[test]
fn a_class_names_its_category_activity_and_event() {
    assert_eq!(Class::ApiActivity.category(), (6, "Application Activity"));
    assert_eq!(Class::UserManagement.category().0, 3);
    assert_eq!(Class::UserManagement.activity(16), "Assign Roles");
    assert_eq!(Class::ApiActivity.activity(99), "Other");
    assert_eq!(Class::EntityManagement.event(), "entity_management");
}

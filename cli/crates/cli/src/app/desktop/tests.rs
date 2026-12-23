use super::{decided, question};
use computer::{App, Decision, Wanted};

#[test]
fn the_question_names_the_applications_and_only_a_yes_allows() {
    let wanted = Wanted {
        apps: vec![App {
            id: "edit".to_string(),
            name: "Editor".to_string(),
        }],
        reason: "to write the note".to_string(),
        clipboard_read: true,
        clipboard_write: false,
        system_keys: false,
    };
    let asked = question(&wanted);
    assert_eq!(asked.body.len(), 3);
    assert!(asked.body[1].contains("Editor (edit)"));
    let long = Wanted {
        reason: "why\n".repeat(500),
        ..wanted
    };
    let body = question(&long).body;
    assert!(body[1].contains("Editor (edit)"));
    assert!(body[2].chars().count() <= 241 && !body[2].contains('\n'));
    assert_eq!(decided(Some(0)), Decision::Background);
    assert_eq!(decided(Some(1)), Decision::Foreground);
    assert_eq!(decided(Some(2)), Decision::Deny);
    assert_eq!(decided(None), Decision::Deny);
}

use super::Told;

#[test]
fn a_conversation_is_named_once_when_it_is_first_kept_and_again_when_it_changes() {
    let told = Told::new(Vec::new());
    for session in ["one", "one", "two"] {
        told.kept(session);
    }
    let held = told.0.into_inner().unwrap();
    assert_eq!(
        String::from_utf8(held.0).unwrap(),
        "{\"type\":\"session\",\"session\":\"one\"}\n{\"type\":\"session\",\"session\":\"two\"}\n"
    );
}

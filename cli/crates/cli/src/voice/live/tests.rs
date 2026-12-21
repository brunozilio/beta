use super::Spoken;

#[test]
fn what_is_said_crosses_as_a_kind_and_a_text_and_comes_back_the_same() {
    let all = [Spoken::Begin, Spoken::Text("Oi.".into()), Spoken::Pause];
    for spoken in all {
        let (kind, text) = spoken.wire();
        assert_eq!(Spoken::read(kind, text), Some(spoken.clone()));
    }
    assert_eq!(Spoken::read("shout", "x"), None);
}

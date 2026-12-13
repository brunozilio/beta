use super::*;

#[test]
fn offsets_are_counted_as_the_platform_counts_them() {
    let text = "a😀b";
    assert_eq!(to_utf16(text, 5), 3);
    assert_eq!(from_utf16(text, 3), 5);
    assert_eq!(from_utf16(text, 9), text.len());
}

#[test]
fn a_composed_accent_is_marked_and_then_committed() {
    let mut draft = Draft::default();
    draft.set("ca");
    let mut composing = Composing::default();
    composing.mark(&mut draft, None, "´", None);
    assert_eq!(draft.text, "ca´");
    assert_eq!(composing.marked, Some(2..4));
    composing.replace(&mut draft, None, "á");
    assert_eq!(draft.text, "caá");
    assert_eq!(draft.cursor, draft.text.len());
    assert_eq!(composing.marked, None);
}

#[test]
fn plain_typing_goes_in_at_the_cursor() {
    let mut draft = Draft::default();
    draft.set("ab");
    draft.left();
    Composing::default().replace(&mut draft, None, "X");
    assert_eq!(draft.text, "aXb");
    assert_eq!(draft.cursor, 2);
}

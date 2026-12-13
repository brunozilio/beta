use super::LANGUAGE;

#[test]
fn the_chosen_language_covers_the_notes_written_while_working() {
    assert!(LANGUAGE.contains("every short note between tool calls while you work"));
    assert!(LANGUAGE.contains("whatever language the person or these instructions are written in"));
}

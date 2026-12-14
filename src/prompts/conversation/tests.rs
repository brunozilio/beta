use super::LANGUAGE;

#[test]
fn the_chosen_language_covers_the_notes_written_while_working() {
    assert!(LANGUAGE.contains("every short note between tool calls while you work"));
    assert!(LANGUAGE.contains("whatever language the person or these instructions are written in"));
}

#[test]
fn what_the_person_tells_a_working_agent_comes_after_a_note_and_nothing_says_nothing() {
    assert_eq!(super::heard(Vec::new()), None);
    let told = super::heard(vec!["look in src".to_string(), "and tests".to_string()]);
    assert_eq!(
        told,
        Some(format!("{}\n\nlook in src\n\nand tests", super::HEARD))
    );
}

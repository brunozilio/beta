use super::{AGENTS_HEADING, LANGUAGE, SKILLS_HEADING};

#[test]
fn the_headings_name_the_tools_as_they_are_offered() {
    assert!(AGENTS_HEADING.contains("`Agent` tool"));
    assert!(SKILLS_HEADING.contains("`Skill` tool"));
}

#[test]
fn the_chosen_language_covers_the_notes_written_while_working() {
    assert!(LANGUAGE.contains("short note between tool calls"));
    assert!(LANGUAGE.contains("whatever language the person or these instructions are written in"));
}

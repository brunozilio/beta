use super::*;

#[test]
fn only_a_panic_that_ends_the_program_gives_the_terminal_back() {
    assert!(ends_the_program(Some("main")));
    assert!(!ends_the_program(Some("pump")));
    assert!(!ends_the_program(None));
}

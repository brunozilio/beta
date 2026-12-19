use super::*;
use crate::parse::parse;

fn program(pattern: &str) -> Vec<Inst> {
    compile(&parse(pattern).unwrap(), false).unwrap()
}

#[test]
fn a_star_loops_back_to_its_split() {
    assert_eq!(
        program("a*"),
        vec![
            Inst::Split(1, 3),
            Inst::Char('a'),
            Inst::Jump(0),
            Inst::Match
        ]
    );
}

#[test]
fn an_alternation_jumps_past_the_other_branches() {
    assert_eq!(
        program("a|b"),
        vec![
            Inst::Split(1, 3),
            Inst::Char('a'),
            Inst::Jump(4),
            Inst::Char('b'),
            Inst::Match
        ]
    );
}

#[test]
fn ignoring_case_stores_folded_characters() {
    let folded = compile(&parse("A").unwrap(), true).unwrap();
    assert_eq!(folded[0], Inst::Char('a'));
}

#[test]
fn a_repeat_that_expands_too_far_is_refused() {
    let node = parse("(a{1000}){1000}").unwrap();
    assert!(
        compile(&node, false)
            .unwrap_err()
            .contains("smaller repeat")
    );
}

#[test]
fn nested_repeats_of_an_empty_group_are_refused_instead_of_looping_forever() {
    let node = parse("((((((){1000}){1000}){1000}){1000}){1000}){1000}").unwrap();
    let began = std::time::Instant::now();
    assert!(
        compile(&node, false)
            .unwrap_err()
            .contains("smaller repeat")
    );
    assert!(began.elapsed() < std::time::Duration::from_secs(5));
    assert!(compile(&parse("(){1000}").unwrap(), false).is_ok());
    assert!(compile(&parse("(ab|cd){0,900}x{1000}").unwrap(), false).is_ok());
}

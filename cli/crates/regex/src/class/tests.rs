use super::*;

fn parsed(text: &str) -> Class {
    let chars: Vec<char> = text.chars().collect();
    bracket(&chars, 0).unwrap().0
}

#[test]
fn ranges_and_single_characters_match_what_they_name() {
    let class = parsed("a-cx]");
    assert!(class.matches('b', false));
    assert!(class.matches('x', false));
    assert!(!class.matches('d', false));
}

#[test]
fn a_caret_first_negates_the_class() {
    let class = parsed("^0-9]");
    assert!(class.matches('a', false));
    assert!(!class.matches('5', false));
}

#[test]
fn a_closing_bracket_first_and_a_dash_last_are_literal() {
    let class = parsed("]-]");
    assert!(class.matches(']', false));
    assert!(class.matches('-', false));
    assert!(!class.matches('a', false));
}

#[test]
fn shorthands_work_inside_a_class() {
    let class = parsed(r"\d_]");
    assert!(class.matches('7', false));
    assert!(class.matches('_', false));
    assert!(!class.matches('a', false));
}

#[test]
fn ignoring_case_matches_the_other_casing() {
    let class = parsed("a-z]");
    assert!(!class.matches('Q', false));
    assert!(class.matches('Q', true));
}

#[test]
fn an_unclosed_class_or_a_backward_range_says_how_to_fix_it() {
    let chars: Vec<char> = "abc".chars().collect();
    assert!(bracket(&chars, 0).unwrap_err().contains("add ]"));
    let chars: Vec<char> = "z-a]".chars().collect();
    assert!(bracket(&chars, 0).unwrap_err().contains("backwards"));
}

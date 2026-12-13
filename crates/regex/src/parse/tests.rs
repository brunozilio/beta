use super::*;

#[test]
fn a_plain_word_is_a_sequence_of_characters() {
    assert_eq!(
        parse("ab").unwrap(),
        Node::Concat(vec![Node::Char('a'), Node::Char('b')])
    );
}

#[test]
fn quantifiers_bind_to_the_atom_before_them() {
    let Node::Concat(items) = parse("ab*").unwrap() else {
        panic!("expected a sequence");
    };
    assert_eq!(items[1], Node::Repeat(Box::new(Node::Char('b')), 0, None));
}

#[test]
fn braces_that_are_not_a_repeat_stay_literal() {
    let Node::Concat(items) = parse("a{x}").unwrap() else {
        panic!("expected a sequence");
    };
    assert_eq!(items[1], Node::Char('{'));
}

#[test]
fn bounded_repeats_read_both_numbers() {
    let Node::Concat(items) = parse("a{2,5}").unwrap() else {
        panic!("expected a sequence");
    };
    assert_eq!(
        items[0],
        Node::Repeat(Box::new(Node::Char('a')), 2, Some(5))
    );
}

#[test]
fn broken_patterns_say_how_to_fix_them() {
    assert!(parse("(a").unwrap_err().contains("add )"));
    assert!(parse("a)").unwrap_err().contains("\\)"));
    assert!(parse("*a").unwrap_err().contains("repeats nothing"));
    assert!(
        parse("a{5,2}")
            .unwrap_err()
            .contains("smaller number first")
    );
    assert!(parse("\\q").unwrap_err().contains("not a known escape"));
    assert!(parse("a\\").unwrap_err().contains("lone"));
}

#[test]
fn deep_nesting_is_refused_instead_of_overflowing() {
    let pattern = format!("{}a{}", "(".repeat(500), ")".repeat(500));
    assert!(parse(&pattern).unwrap_err().contains("nest deeper"));
}

use super::Thought;

#[test]
fn the_first_piece_of_a_thought_goes_at_once_and_the_rest_in_larger_pieces() {
    let mut thought = Thought::default();
    assert_eq!(thought.push("Reading "), Some("Reading ".to_string()));
    assert_eq!(thought.push("the form"), None);
    assert_eq!(
        thought.push(" first.\n"),
        Some("the form first.\n".to_string())
    );
    let long = "word ".repeat(40);
    assert_eq!(thought.push(&long), Some(long.clone()));
    assert_eq!(thought.push("tail"), None);
    assert_eq!(thought.close(), Some("tail".to_string()));
}

#[test]
fn closing_without_a_thought_says_nothing_and_a_thought_closes_once() {
    let mut thought = Thought::default();
    assert_eq!(thought.close(), None);
    assert_eq!(thought.push("Hm."), Some("Hm.".to_string()));
    assert_eq!(thought.close(), Some(String::new()));
    assert_eq!(thought.close(), None);
}

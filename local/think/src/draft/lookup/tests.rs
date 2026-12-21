use super::lookup;

#[test]
fn a_repeated_phrase_offers_what_followed_it_last_time() {
    let tokens = [1, 2, 3, 4, 5, 6, 9, 1, 2];
    assert_eq!(lookup(&tokens, 3), vec![4, 5, 6, 9, 1, 2, 3]);
}

#[test]
fn the_latest_match_wins_and_a_shorter_key_is_tried_next() {
    let tokens = [7, 8, 1, 7, 8, 2, 5, 7];
    assert_eq!(lookup(&tokens, 8), vec![2, 5, 7, 8]);
}

#[test]
fn nothing_repeated_offers_nothing() {
    assert!(lookup(&[1, 2, 3], 4).is_empty());
}

use super::changed;

#[test]
fn only_the_changed_words_are_emphasised() {
    let (old, new) = changed("let x = old(1);", "let x = new(1);");
    let spans = |ranges: Vec<std::ops::Range<usize>>| {
        ranges.iter().map(|r| (r.start, r.end)).collect::<Vec<_>>()
    };
    assert_eq!((spans(old), spans(new)), (vec![(8, 11)], vec![(8, 11)]));
    let (old, new) = changed("abc", "xyz");
    assert!(old.is_empty() && new.is_empty());
}

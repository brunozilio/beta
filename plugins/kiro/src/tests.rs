#[test]
fn every_language_translates_the_same_texts_with_one_tab_each() {
    let offer = super::offer();
    let gaps = commands::fixtures::untranslated(&[], &[], &offer.words, &[]);
    assert!(gaps.is_empty(), "{gaps:?}");
}

use commands::views::connectors::catalog::{preset, watching};

#[test]
fn the_service_and_its_watches_are_ones_the_program_takes() {
    let offer = super::offer().unwrap();
    assert_eq!(offer.connectors.len(), 1);
    assert_eq!(preset(&offer.connectors[0]).unwrap().name, "confluence");
    assert_eq!(offer.watches.len(), 0);
    for each in &offer.watches {
        assert_eq!(watching(each).unwrap().service, "confluence");
    }
}

#[test]
fn every_text_the_service_shows_is_translated_in_every_language() {
    let offer = super::offer().unwrap();
    let gaps =
        commands::fixtures::untranslated(&offer.connectors, &offer.watches, &offer.words, &[]);
    assert!(gaps.is_empty(), "{gaps:?}");
}

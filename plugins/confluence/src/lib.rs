use plugin::guest::{Offer, catalogued};

const CATALOG: &str = include_str!("../catalog.json");

const WORDS: [(&str, &str); 5] = [
    ("portuguese", include_str!("../words/portuguese.tsv")),
    ("spanish", include_str!("../words/spanish.tsv")),
    ("french", include_str!("../words/french.tsv")),
    ("german", include_str!("../words/german.tsv")),
    ("italian", include_str!("../words/italian.tsv")),
];

pub fn offer() -> Result<Offer, String> {
    catalogued(CATALOG, &WORDS)
}

#[cfg(test)]
mod tests {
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
        let gaps = testkit::untranslated(&offer.connectors, &offer.watches, &offer.words, &[]);
        assert!(gaps.is_empty(), "{gaps:?}");
    }
}

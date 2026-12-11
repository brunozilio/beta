mod defaults;
pub mod kiro;

use plugin::guest::Offer;
use std::sync::Arc;

const WORDS: [(&str, &str); 5] = [
    ("portuguese", include_str!("../words/portuguese.tsv")),
    ("spanish", include_str!("../words/spanish.tsv")),
    ("french", include_str!("../words/french.tsv")),
    ("german", include_str!("../words/german.tsv")),
    ("italian", include_str!("../words/italian.tsv")),
];

pub fn offer() -> Offer {
    let words = WORDS
        .iter()
        .map(|(language, text)| (language.to_string(), text.to_string()));
    Offer {
        providers: vec![Arc::new(kiro::Kiro)],
        words: words.collect(),
        ..Offer::default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_language_translates_the_same_texts_with_one_tab_each() {
        let offer = super::offer();
        let gaps = testkit::untranslated(&[], &[], &offer.words, &[]);
        assert!(gaps.is_empty(), "{gaps:?}");
    }
}

pub mod antigravity;
mod defaults;
pub mod prices;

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
        providers: vec![Arc::new(antigravity::Antigravity)],
        sign_ins: vec![(antigravity::ID, antigravity::sign_in)],
        tiers: antigravity::TIERS.to_vec(),
        words: words.collect(),
        ..Offer::default()
    }
}

#[cfg(test)]
mod tests;

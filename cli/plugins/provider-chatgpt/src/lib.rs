pub mod chatgpt;
mod defaults;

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
        providers: vec![Arc::new(chatgpt::Chatgpt)],
        sign_ins: vec![(chatgpt::ID, chatgpt::sign_in)],
        tiers: chatgpt::TIERS.to_vec(),
        words: words.collect(),
        ..Offer::default()
    }
}

#[cfg(test)]
mod tests;

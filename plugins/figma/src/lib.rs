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
mod tests;

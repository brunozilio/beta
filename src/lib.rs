mod flow;
mod veracode;

use plugin::guest::{Offer, catalogued};
use std::sync::Arc;

pub use flow::{AGENTS, SKILLS};
pub use veracode::Veracode;

const CATALOG: &str = include_str!("../catalog.json");

const WORDS: [(&str, &str); 5] = [
    ("portuguese", include_str!("../words/portuguese.tsv")),
    ("spanish", include_str!("../words/spanish.tsv")),
    ("french", include_str!("../words/french.tsv")),
    ("german", include_str!("../words/german.tsv")),
    ("italian", include_str!("../words/italian.tsv")),
];

pub fn offer() -> Result<Offer, String> {
    let mut offer = catalogued(CATALOG, &WORDS)?;
    offer.signers = vec![Arc::new(Veracode)];
    offer.skills = flow::written(SKILLS);
    offer.agents = flow::written(AGENTS);
    Ok(offer)
}

#[cfg(test)]
mod tests;

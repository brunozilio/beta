mod flow;
mod frozen;
mod present;
mod service_map;
mod veracode;

use plugin::guest::{Offer, catalogued};
use plugin::model::Model;
use std::sync::Arc;

pub use flow::{AGENTS, SKILLS};
pub use frozen::{Changed, Frozen};
pub use present::Present;
pub use service_map::ServiceMap;
pub use veracode::Veracode;

pub const REVIEW: &str = "review";
const REVIEWERS: &str =
    "the three reviewers; another model than the author's catches what it misses";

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
    offer.tools = vec![Arc::new(ServiceMap), Arc::new(Present)];
    offer.hooks = frozen::hooks();
    offer.models = vec![Model::new(REVIEW, REVIEWERS)];
    Ok(offer)
}

#[cfg(test)]
mod tests;

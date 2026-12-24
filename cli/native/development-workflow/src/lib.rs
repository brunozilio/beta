mod frozen;
mod present;
mod review_map;
mod service_map;
mod task_result;
mod team;
mod veracode;

use plugin::guest::{Offer, catalogued};
use plugin::model::Model;
use plugin::written;
use std::sync::Arc;
use toolbox::brand::fill;

pub use frozen::{Changed, Frozen};
pub use present::Present;
pub use review_map::ReviewMap;
pub use service_map::ServiceMap;
pub use task_result::TaskResult;
pub use team::{AGENTS, SKILLS};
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
    offer.skills = written::all(SKILLS, fill);
    offer.agents = written::all(AGENTS, fill);
    offer.tools = vec![
        Arc::new(ServiceMap),
        Arc::new(Present),
        Arc::new(ReviewMap),
        Arc::new(TaskResult),
    ];
    offer.hooks = frozen::hooks();
    offer.hooks.extend(review_map::evidence::hooks());
    offer.models = vec![Model::new(REVIEW, REVIEWERS)];
    Ok(offer)
}

#[cfg(test)]
mod tests;

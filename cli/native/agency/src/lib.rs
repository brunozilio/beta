mod team;

use plugin::guest::Offer;
use plugin::written;
use toolbox::brand::fill;

pub use team::{AGENTS, SKILLS};

pub fn offer() -> Result<Offer, String> {
    Ok(Offer {
        skills: written::all(SKILLS, fill),
        agents: written::all(AGENTS, fill),
        ..Offer::default()
    })
}

#[cfg(test)]
mod tests;

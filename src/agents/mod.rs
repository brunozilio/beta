mod explore;
mod fork;
mod general_purpose;
mod implementer;
mod main;
mod plan;
mod quality_reviewer;
mod security_reviewer;
mod spec_reviewer;
mod sre;

use sdk::Agent;

pub fn all() -> Vec<Box<dyn Agent>> {
    vec![
        Box::new(main::Main),
        Box::new(explore::Explore),
        Box::new(plan::Plan),
        Box::new(implementer::Implementer),
        Box::new(general_purpose::GeneralPurpose),
        Box::new(fork::Fork),
        Box::new(spec_reviewer::SpecReviewer),
        Box::new(quality_reviewer::QualityReviewer),
        Box::new(security_reviewer::SecurityReviewer),
        Box::new(sre::Sre),
    ]
}

#[cfg(test)]
mod tests;

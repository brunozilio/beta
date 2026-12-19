use plugin::guest::Offer;
use plugin::written::Written;

macro_rules! skills {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../skills/", $name, "/SKILL.md")))),*]
    };
}

macro_rules! agents {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../agents/", $name, ".md")))),*]
    };
}

pub const SKILLS: &[(&str, &str)] = skills![
    "agency",
    "client-onboarding",
    "content-flow",
    "content-calendar",
    "captions-and-scripts",
    "humanize-copy",
    "social-publishing",
    "seo-audit",
    "trend-research",
    "art-direction",
    "video-direction",
    "video-delivery",
    "agency-setup",
    "agency-retro",
    "paid-media",
    "ad-testing",
    "ad-creative",
    "ad-policy",
    "ad-orders",
    "ad-results",
    "ad-economics",
];

pub const AGENTS: &[(&str, &str)] = agents![
    "content_strategist",
    "social_media",
    "copy_editor",
    "seo_analyst",
    "researcher",
    "art_director",
    "video_editor",
    "media_strategist",
    "ad_copywriter",
    "creative_director",
    "policy_reviewer",
    "results_analyst",
    "media_finance",
    "ad_operator",
];

fn written(listed: &[(&str, &str)]) -> Vec<Written> {
    listed
        .iter()
        .map(|(name, document)| Written::new(name, document))
        .collect()
}

pub fn offer() -> Offer {
    Offer {
        skills: written(SKILLS),
        agents: written(AGENTS),
        ..Offer::default()
    }
}

#[cfg(test)]
mod tests;

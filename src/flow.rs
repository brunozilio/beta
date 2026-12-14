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
    "task",
    "discover",
    "story",
    "spec",
    "scenarios",
    "automate",
    "implement",
    "mutation",
    "review",
    "deliver",
    "cross-specs",
    "release",
    "validate",
    "retro",
    "incident",
    "init",
];

pub const AGENTS: &[(&str, &str)] = agents![
    "plan",
    "implementer",
    "quality_reviewer",
    "security_reviewer",
    "spec_reviewer",
    "sre",
];

pub fn written(listed: &[(&str, &str)]) -> Vec<Written> {
    listed
        .iter()
        .map(|(name, document)| Written::new(name, &toolbox::brand::fill(document)))
        .collect()
}

#[cfg(test)]
mod tests;

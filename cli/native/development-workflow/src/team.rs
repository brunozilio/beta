use plugin::{agents, skills};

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

#[cfg(test)]
mod tests;

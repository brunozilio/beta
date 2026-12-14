use sdk::Skill;
use std::sync::OnceLock;

pub struct ConsolidateMemory;

impl Skill for ConsolidateMemory {
    fn name(&self) -> &'static str {
        "consolidate-memory"
    }

    fn description(&self) -> &'static str {
        crate::memory::skill_description()
    }

    fn instructions(&self) -> &'static str {
        static TEXT: OnceLock<String> = OnceLock::new();
        TEXT.get_or_init(|| crate::memory::skill(&toolbox::brand::fill("{folder}/memory")))
    }

    fn user_invocable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;

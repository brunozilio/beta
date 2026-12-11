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
        TEXT.get_or_init(|| crate::memory::skill(&sys::brand::fill("{folder}/memory")))
    }

    fn user_invocable(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_agent_calls_it_and_it_points_to_the_memory_folder_of_the_workspace() {
        assert!(!ConsolidateMemory.user_invocable());
        let text = ConsolidateMemory.instructions();
        assert!(text.contains(&sys::brand::fill("`{folder}/memory/`")));
        assert!(
            text.contains("## Phase 1: Take stock") && text.contains("Finish with a short summary")
        );
    }
}

mod explore;
mod fork;
mod general_purpose;
mod main;
mod plan;
mod quality_reviewer;
mod security_reviewer;
mod spec_reviewer;

use sdk::Agent;

pub fn all() -> Vec<Box<dyn Agent>> {
    vec![
        Box::new(main::Main),
        Box::new(explore::Explore),
        Box::new(plan::Plan),
        Box::new(general_purpose::GeneralPurpose),
        Box::new(fork::Fork),
        Box::new(spec_reviewer::SpecReviewer),
        Box::new(quality_reviewer::QualityReviewer),
        Box::new(security_reviewer::SecurityReviewer),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;
    use crate::tools;

    #[test]
    fn every_agent_has_a_unique_name_and_a_prompt() {
        let agents = all();
        let mut names: Vec<&str> = agents.iter().map(|agent| agent.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), agents.len());
        assert!(
            agents
                .iter()
                .all(|a| !a.instructions().is_empty() && !a.description().is_empty())
        );
    }

    #[test]
    fn every_listed_tool_is_a_registered_tool() {
        let registered: Vec<&str> = tools::all().iter().map(|tool| tool.name()).collect();
        for agent in all() {
            for name in agent.tools().unwrap_or_default() {
                assert!(registered.contains(name), "{} lists {name}", agent.name());
            }
        }
    }
}

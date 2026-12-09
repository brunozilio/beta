mod commit;
mod deliver;
mod implement;
mod review;
mod run_and_check;
mod spec;

use sdk::Skill;

pub fn all() -> Vec<Box<dyn Skill>> {
    vec![
        Box::new(run_and_check::RunAndCheck),
        Box::new(commit::Commit),
        Box::new(spec::Spec),
        Box::new(implement::Implement),
        Box::new(review::Review),
        Box::new(deliver::Deliver),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;
    use sdk::Skill;

    #[test]
    fn the_review_skill_names_only_agents_that_exist() {
        let agents = crate::agents::all();
        let review = super::review::Review.instructions();
        for name in ["spec_reviewer", "quality_reviewer", "security_reviewer"] {
            assert!(review.contains(name), "{name}");
            assert!(agents.iter().any(|agent| agent.name() == name), "{name}");
        }
    }

    #[test]
    fn every_skill_has_a_unique_name_and_instructions() {
        let skills = all();
        let mut names: Vec<&str> = skills.iter().map(|skill| skill.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), skills.len());
        assert!(
            skills
                .iter()
                .all(|s| !s.instructions().is_empty() && !s.description().is_empty())
        );
    }
}

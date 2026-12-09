mod commit;
mod run_and_check;

use sdk::Skill;

pub fn all() -> Vec<Box<dyn Skill>> {
    vec![
        Box::new(run_and_check::RunAndCheck),
        Box::new(commit::Commit),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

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

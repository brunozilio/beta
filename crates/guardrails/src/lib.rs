mod budget;
mod foreground;
mod gate;
mod repeat;
mod secrets;
#[cfg(test)]
mod testing;
mod workspace;
mod worktrees;

pub use budget::Budget;
pub use foreground::Foreground;
pub use gate::Gate;
pub use repeat::{Loop, Retry};
pub use secrets::Secrets;
pub use workspace::Workspace;
pub use worktrees::Worktrees;

use sdk::Guardrail;

pub fn standard() -> Vec<Box<dyn Guardrail>> {
    vec![
        Box::new(Workspace),
        Box::new(Secrets),
        Box::new(Foreground),
        Box::new(Retry),
        Box::new(Loop { limit: 3 }),
        Box::new(Budget { limit: 50 }),
    ]
}

#[cfg(test)]
mod tests {
    use super::standard;

    #[test]
    fn every_standard_guardrail_has_its_own_name() {
        let mut names: Vec<&str> = standard().iter().map(|each| each.name()).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}

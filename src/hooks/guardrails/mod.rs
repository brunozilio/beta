mod audit;
mod budget;
mod failures;
mod foreground;
mod frozen;
mod repeat;
mod secrets;
#[cfg(test)]
mod testing;
mod workspace;
mod worktrees;
mod writes;

use audit::Audit;
use budget::Budget;
use failures::Failures;
use foreground::Foreground;
use frozen::Frozen;
use repeat::{Cycle, Loop, Retry};
use sdk::Guardrail;
use secrets::Secrets;
use workspace::Workspace;
use worktrees::Worktrees;

pub use secrets::protected;

pub fn all(checkouts: Vec<String>, home: &str) -> Vec<Box<dyn Guardrail>> {
    vec![
        Box::new(Workspace),
        Box::new(Secrets {
            home: home.to_string(),
        }),
        Box::new(Foreground),
        Box::new(Failures { limit: 5 }),
        Box::new(Retry),
        Box::new(Loop { limit: 3 }),
        Box::new(Cycle),
        Box::new(Budget { limit: 50 }),
        Box::new(Frozen),
        Box::new(Audit),
        Box::new(Worktrees { checkouts }),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn every_guardrail_has_its_own_name() {
        let mut names: Vec<&str> = all(Vec::new(), "/home/me")
            .iter()
            .map(|each| each.name())
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}

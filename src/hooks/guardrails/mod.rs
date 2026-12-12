pub(crate) mod credentials;
mod exceptions;
mod failures;
mod foreground;
mod frozen;
mod plain;
mod repeat;
pub(crate) mod secrets;
#[cfg(test)]
mod testing;
mod workspace;
mod worktrees;
mod writes;

use credentials::Credentials;
use failures::Failures;
use foreground::Foreground;
use frozen::Frozen;
use repeat::{Cycle, Loop, Retry};
use sdk::Guardrail;
use secrets::Secrets;
use workspace::Workspace;
use worktrees::Worktrees;

pub use secrets::protected;
pub use worktrees::{
    IGNORED, SWITCH as WORKTREE_GUARDRAIL, keep_out_of_git, switched_on as worktree_guardrail,
    worktrees,
};

pub fn all(checkouts: Vec<String>, config: &json::Value, home: &str) -> Vec<Box<dyn Guardrail>> {
    vec![
        Box::new(Workspace),
        Box::new(Secrets {
            home: home.to_string(),
        }),
        Box::new(Credentials),
        Box::new(Foreground),
        Box::new(Failures { limit: 5 }),
        Box::new(Retry),
        Box::new(Loop { limit: 3 }),
        Box::new(Cycle),
        Box::new(Frozen),
        Box::new(Worktrees::new(checkouts, config)),
    ]
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn every_guardrail_has_its_own_name() {
        let mut names: Vec<&str> = all(Vec::new(), &json::Value::Null, "/home/me")
            .iter()
            .map(|each| each.name())
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}

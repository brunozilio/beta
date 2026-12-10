use sdk::{Attempt, Guardrail, Past};

pub struct Failures {
    pub limit: usize,
}

impl Guardrail for Failures {
    fn name(&self) -> &'static str {
        "failures"
    }

    fn check(&self, _attempt: &Attempt, past: &[Past]) -> Result<(), String> {
        let failed = past.iter().rev().take_while(|each| !each.ok).count();
        if failed < self.limit {
            return Ok(());
        }
        Err(format!(
            "the last {} calls all failed; stop calling tools and tell the person what fails and what you tried",
            self.limit
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Failures;
    use crate::hooks::guardrails::testing::{attempt, past};
    use sdk::Guardrail;

    #[test]
    fn calls_are_refused_once_the_limit_of_failures_in_a_row_is_reached() {
        let guard = Failures { limit: 3 };
        let next = attempt("read", "{}", &[]);
        let failed = [
            past("bash", "{}", false),
            past("read", "{}", false),
            past("grep", "{}", false),
        ];
        assert!(guard.check(&next.get(), &failed[..2]).is_ok());
        let refused = guard.check(&next.get(), &failed).unwrap_err();
        assert!(refused.contains("tell the person what fails"));
    }

    #[test]
    fn a_call_that_succeeds_resets_the_count() {
        let guard = Failures { limit: 2 };
        let next = attempt("read", "{}", &[]);
        let mixed = [
            past("bash", "{}", false),
            past("read", "{}", true),
            past("grep", "{}", false),
        ];
        assert!(guard.check(&next.get(), &mixed).is_ok());
        assert!(guard.check(&next.get(), &[]).is_ok());
    }
}

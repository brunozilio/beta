use sdk::{Attempt, Guardrail, Past};

pub struct Budget {
    pub limit: usize,
}

impl Guardrail for Budget {
    fn name(&self) -> &'static str {
        "budget"
    }

    fn check(&self, _attempt: &Attempt, past: &[Past]) -> Result<(), String> {
        if past.len() < self.limit {
            return Ok(());
        }
        Err(format!(
            "{} tool calls were made for this request; stop and tell the person where things stand",
            self.limit
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Budget;
    use crate::hooks::guardrails::testing::{attempt, past};
    use sdk::Guardrail;

    #[test]
    fn calls_are_allowed_until_the_limit_is_reached() {
        let budget = Budget { limit: 2 };
        let next = attempt("read", "{}", &[]);
        let one = [past("read", "{}", true)];
        let two = [past("read", "{}", true), past("grep", "{}", true)];
        assert!(budget.check(&next.get(), &one).is_ok());
        assert!(budget.check(&next.get(), &two).is_err());
    }
}

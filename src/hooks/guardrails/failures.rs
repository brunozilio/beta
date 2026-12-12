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
mod tests;

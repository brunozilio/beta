use sdk::{Attempt, Past};

pub struct Failures {
    pub limit: usize,
}

impl Failures {
    pub(super) fn check(&self, _attempt: &Attempt, past: &[Past]) -> Result<(), String> {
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

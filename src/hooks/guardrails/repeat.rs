use sdk::{Attempt, Guardrail, Past};

fn key(past: &Past) -> (&str, &str) {
    (&past.tool, &past.args)
}

fn same(attempt: &Attempt, past: &Past, args: &str) -> bool {
    key(past) == (attempt.tool, args)
}

pub struct Loop {
    pub limit: usize,
}

impl Guardrail for Loop {
    fn name(&self) -> &'static str {
        "loop"
    }

    fn check(&self, attempt: &Attempt, past: &[Past]) -> Result<(), String> {
        let args = attempt.args.to_json();
        let repeats = past
            .iter()
            .rev()
            .take_while(|each| same(attempt, each, &args));
        if repeats.count() < self.limit {
            return Ok(());
        }
        Err(format!(
            "this exact call was already made {} times in a row; try a different approach",
            self.limit
        ))
    }
}

pub struct Retry;

impl Guardrail for Retry {
    fn name(&self) -> &'static str {
        "retry"
    }

    fn check(&self, attempt: &Attempt, past: &[Past]) -> Result<(), String> {
        let args = attempt.args.to_json();
        match past.last() {
            Some(last) if !last.ok && same(attempt, last, &args) => Err(
                "this exact call just failed; change the arguments or try another way".to_string(),
            ),
            _ => Ok(()),
        }
    }
}

pub struct Cycle;

impl Guardrail for Cycle {
    fn name(&self) -> &'static str {
        "cycle"
    }

    fn check(&self, attempt: &Attempt, past: &[Past]) -> Result<(), String> {
        let args = attempt.args.to_json();
        let Some([first, other, again, last]) = past.last_chunk::<4>() else {
            return Ok(());
        };
        let repeats = same(attempt, first, &args) && same(attempt, again, &args);
        if !repeats || key(other) != key(last) || same(attempt, other, &args) {
            return Ok(());
        }
        Err(
            "the last calls alternate between the same two calls and this one starts the cycle again; stop repeating them and try a different approach"
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests;

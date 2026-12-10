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
mod tests {
    use super::{Cycle, Loop, Retry};
    use crate::hooks::guardrails::testing::{attempt, past};
    use sdk::Guardrail;

    const ARGS: &str = r#"{"path":"a.rs"}"#;

    #[test]
    fn the_same_call_in_a_row_is_stopped_at_the_limit() {
        let guard = Loop { limit: 3 };
        let next = attempt("read", ARGS, &[]);
        let twice = [past("read", ARGS, true), past("read", ARGS, true)];
        assert!(guard.check(&next.get(), &twice).is_ok());
        let thrice = [twice[0].clone(), twice[0].clone(), twice[0].clone()];
        assert!(guard.check(&next.get(), &thrice).is_err());
    }

    #[test]
    fn a_different_call_in_between_resets_the_count() {
        let guard = Loop { limit: 2 };
        let next = attempt("read", ARGS, &[]);
        let mixed = [
            past("read", ARGS, true),
            past("grep", "{}", true),
            past("read", ARGS, true),
        ];
        assert!(guard.check(&next.get(), &mixed).is_ok());
        assert!(
            guard
                .check(&attempt("read", "{}", &[]).get(), &mixed)
                .is_ok()
        );
    }

    #[test]
    fn a_call_that_just_failed_cannot_be_repeated_unchanged() {
        let next = attempt("bash", ARGS, &[]);
        assert!(
            Retry
                .check(&next.get(), &[past("bash", ARGS, false)])
                .is_err()
        );
        assert!(
            Retry
                .check(&next.get(), &[past("bash", ARGS, true)])
                .is_ok()
        );
        let fixed_between = [past("bash", ARGS, false), past("edit", "{}", true)];
        assert!(Retry.check(&next.get(), &fixed_between).is_ok());
        assert!(Retry.check(&next.get(), &[]).is_ok());
    }

    #[test]
    fn two_calls_alternating_twice_cannot_start_a_third_round() {
        let cycle = [
            past("read", ARGS, true),
            past("grep", "{}", true),
            past("read", ARGS, true),
            past("grep", "{}", true),
        ];
        let again = attempt("read", ARGS, &[]);
        assert!(Cycle.check(&again.get(), &cycle).is_err());
        assert!(Cycle.check(&again.get(), &cycle[..3]).is_ok());
        let other = attempt("read", r#"{"path":"b.rs"}"#, &[]);
        assert!(Cycle.check(&other.get(), &cycle).is_ok());
    }

    #[test]
    fn a_different_call_inside_the_cycle_breaks_it() {
        let next = attempt("read", ARGS, &[]);
        let broken = [
            past("read", ARGS, true),
            past("grep", "{}", true),
            past("read", ARGS, true),
            past("list", "{}", true),
        ];
        assert!(Cycle.check(&next.get(), &broken).is_ok());
        let same_call = [
            past("read", ARGS, true),
            past("read", ARGS, true),
            past("read", ARGS, true),
            past("read", ARGS, true),
        ];
        assert!(Cycle.check(&next.get(), &same_call).is_ok());
    }

    #[test]
    fn a_refused_cycle_stays_refused_until_another_call_is_made() {
        let next = attempt("grep", "{}", &[]);
        let refused = [
            past("grep", "{}", true),
            past("read", ARGS, true),
            past("grep", "{}", true),
            past("read", ARGS, false),
        ];
        assert!(Cycle.check(&next.get(), &refused).is_err());
    }
}

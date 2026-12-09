use sdk::{Attempt, Decision, Guardrail, Mode, Past};

pub struct Gate {
    guardrails: Vec<Box<dyn Guardrail>>,
    always: Vec<String>,
    past: Vec<Past>,
}

impl Gate {
    pub fn new(guardrails: Vec<Box<dyn Guardrail>>) -> Self {
        Gate {
            guardrails,
            always: Vec::new(),
            past: Vec::new(),
        }
    }

    pub fn begin(&mut self) {
        self.past.clear();
    }

    pub fn judge(&self, mode: &dyn Mode, attempt: &Attempt) -> Decision {
        for guardrail in &self.guardrails {
            if let Err(reason) = guardrail.check(attempt, &self.past) {
                return Decision::Deny(format!(
                    "blocked by the {} guardrail: {reason}",
                    guardrail.name()
                ));
            }
        }
        match mode.decide(attempt) {
            Decision::Ask if self.always.iter().any(|tool| tool == attempt.tool) => Decision::Allow,
            decision => decision,
        }
    }

    pub fn always(&mut self, tool: &str) {
        if !self.always.iter().any(|known| known == tool) {
            self.always.push(tool.to_string());
        }
    }

    pub fn record(&mut self, past: Past) {
        self.past.push(past);
    }
}

#[cfg(test)]
mod tests {
    use super::Gate;
    use crate::testing::{attempt, past};
    use crate::{Budget, standard};
    use sdk::{Attempt, Decision, Mode};

    struct Careful;

    impl Mode for Careful {
        fn name(&self) -> &'static str {
            "careful"
        }

        fn footer(&self) -> &'static str {
            ""
        }

        fn decide(&self, attempt: &Attempt) -> Decision {
            match attempt.tool {
                "read" => Decision::Allow,
                "launch" => Decision::Deny("never".to_string()),
                _ => Decision::Ask,
            }
        }
    }

    #[test]
    fn the_mode_decides_when_no_guardrail_objects() {
        let gate = Gate::new(standard());
        assert_eq!(
            gate.judge(&Careful, &attempt("read", "{}", &[]).get()),
            Decision::Allow
        );
        assert_eq!(
            gate.judge(&Careful, &attempt("bash", "{}", &[]).get()),
            Decision::Ask
        );
    }

    #[test]
    fn always_turns_asking_into_allowing_but_never_lifts_a_denial() {
        let mut gate = Gate::new(standard());
        gate.always("bash");
        gate.always("launch");
        assert_eq!(
            gate.judge(&Careful, &attempt("bash", "{}", &[]).get()),
            Decision::Allow
        );
        assert!(matches!(
            gate.judge(&Careful, &attempt("launch", "{}", &[]).get()),
            Decision::Deny(_)
        ));
    }

    #[test]
    fn a_guardrail_wins_over_the_mode_and_over_always() {
        let mut gate = Gate::new(vec![Box::new(Budget { limit: 1 })]);
        gate.always("read");
        gate.record(past("read", "{}", true));
        let decision = gate.judge(&Careful, &attempt("read", "{}", &[]).get());
        assert!(matches!(decision, Decision::Deny(reason) if reason.contains("budget")));
        gate.begin();
        assert_eq!(
            gate.judge(&Careful, &attempt("read", "{}", &[]).get()),
            Decision::Allow
        );
    }
}

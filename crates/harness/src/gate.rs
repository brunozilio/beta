use sdk::{Attempt, Decision, Guardrail, Mode, Past};

#[derive(Default)]
pub struct Gate {
    always: Vec<String>,
    past: Vec<Past>,
}

impl Gate {
    pub fn begin(&mut self) {
        self.past.clear();
    }

    pub fn judge(
        &self,
        guardrails: &[Box<dyn Guardrail>],
        mode: &dyn Mode,
        attempt: &Attempt,
    ) -> Decision {
        if let Err(reason) = self.check(guardrails, attempt) {
            return Decision::Deny(reason);
        }
        match mode.decide(attempt) {
            Decision::Ask if self.always.iter().any(|tool| tool == attempt.tool) => Decision::Allow,
            decision => decision,
        }
    }

    pub fn check(
        &self,
        guardrails: &[Box<dyn Guardrail>],
        attempt: &Attempt,
    ) -> Result<(), String> {
        for guardrail in guardrails {
            if let Err(reason) = guardrail.check(attempt, &self.past) {
                return Err(format!(
                    "blocked by the {} guardrail: {reason}",
                    guardrail.name()
                ));
            }
        }
        Ok(())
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
    use json::Value;
    use sdk::{Attempt, Decision, Guardrail, Mode, Past};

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

    struct Once;

    impl Guardrail for Once {
        fn name(&self) -> &'static str {
            "once"
        }

        fn check(&self, _attempt: &Attempt, past: &[Past]) -> Result<(), String> {
            match past.is_empty() {
                true => Ok(()),
                false => Err("one call per request".to_string()),
            }
        }
    }

    fn judged(gate: &Gate, guardrails: &[Box<dyn Guardrail>], tool: &str) -> Decision {
        let attempt = Attempt {
            tool,
            args: &Value::Null,
            read_only: false,
            edits: false,
            paths: &[],
            granted: &[],
            root: "/work",
            files: &testkit::Memory::default(),
        };
        gate.judge(guardrails, &Careful, &attempt)
    }

    #[test]
    fn the_mode_decides_when_no_guardrail_objects() {
        let gate = Gate::default();
        let rails: Vec<Box<dyn Guardrail>> = vec![Box::new(Once)];
        assert_eq!(judged(&gate, &rails, "read"), Decision::Allow);
        assert_eq!(judged(&gate, &rails, "bash"), Decision::Ask);
    }

    #[test]
    fn always_turns_asking_into_allowing_but_never_lifts_a_denial() {
        let mut gate = Gate::default();
        gate.always("bash");
        gate.always("launch");
        assert_eq!(judged(&gate, &[], "bash"), Decision::Allow);
        assert!(matches!(judged(&gate, &[], "launch"), Decision::Deny(_)));
    }

    #[test]
    fn a_guardrail_wins_over_the_mode_and_over_always_until_the_next_request() {
        let mut gate = Gate::default();
        let rails: Vec<Box<dyn Guardrail>> = vec![Box::new(Once)];
        gate.always("read");
        gate.record(Past {
            tool: "read".to_string(),
            args: "{}".to_string(),
            ok: true,
        });
        let decision = judged(&gate, &rails, "read");
        assert!(matches!(decision, Decision::Deny(reason) if reason.contains("once guardrail")));
        gate.begin();
        assert_eq!(judged(&gate, &rails, "read"), Decision::Allow);
    }
}

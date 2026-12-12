use sdk::{Attempt, Decision, Guardrail, Mode, Past, Skill};

#[derive(Default)]
pub struct Gate {
    always: Vec<String>,
    past: Vec<Past>,
    loaded: Vec<String>,
    armed: Vec<String>,
}

impl Gate {
    pub fn begin(&mut self) {
        self.past.clear();
        self.loaded = std::mem::take(&mut self.armed);
    }

    pub fn judge(
        &self,
        guardrails: &[Box<dyn Guardrail>],
        mode: &dyn Mode,
        skills: &[Box<dyn Skill>],
        attempt: &Attempt,
    ) -> Decision {
        if let Err(reason) = self.check(guardrails, attempt) {
            return Decision::Deny(reason);
        }
        if let Some(skill) = attempt.skill
            && !self.loaded.iter().any(|known| known == skill)
        {
            return Decision::Deny(format!(
                "{} works only while the {skill} skill runs",
                attempt.tool
            ));
        }
        let decision = mode.decide(attempt);
        if matches!(decision, Decision::Deny(_)) {
            return decision;
        }
        if let Some(reason) = confirmed(guardrails, attempt) {
            return Decision::Confirm(reason);
        }
        match decision {
            Decision::Ask if attempt.skill.is_some() => Decision::Allow,
            Decision::Ask if self.always.iter().any(|tool| tool == attempt.tool) => Decision::Allow,
            Decision::Ask if self.skilled(skills, attempt) => Decision::Allow,
            decision => decision,
        }
    }

    pub fn load(&mut self, skill: &str) {
        if !self.loaded.iter().any(|known| known == skill) {
            self.loaded.push(skill.to_string());
        }
    }

    pub fn arm(&mut self, skill: &str) {
        self.armed = vec![skill.to_string()];
    }

    fn skilled(&self, skills: &[Box<dyn Skill>], attempt: &Attempt) -> bool {
        let loaded = |name: &str| self.loaded.iter().any(|known| known == name);
        skills
            .iter()
            .any(|skill| loaded(skill.name()) && skill.allows(attempt))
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

fn confirmed(guardrails: &[Box<dyn Guardrail>], attempt: &Attempt) -> Option<String> {
    guardrails.iter().find_map(|guardrail| {
        let reason = guardrail.confirm(attempt)?;
        Some(format!("the {} guardrail asks: {reason}", guardrail.name()))
    })
}

#[cfg(test)]
mod tests {
    use super::Gate;
    use json::Value;
    use sdk::{Attempt, Decision, Guardrail, Mode, Past, Skill};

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
            root: "/work",
            files: &testkit::Memory::default(),
            skill: None,
        };
        gate.judge(guardrails, &Careful, &[], &attempt)
    }

    struct Wary;

    impl Guardrail for Wary {
        fn name(&self) -> &'static str {
            "wary"
        }

        fn check(&self, _attempt: &Attempt, _past: &[Past]) -> Result<(), String> {
            Ok(())
        }

        fn confirm(&self, attempt: &Attempt) -> Option<String> {
            (attempt.tool != "launch").then(|| "a token".to_string())
        }
    }

    #[test]
    fn a_guardrail_that_asks_wins_over_allow_and_always_but_never_over_a_denial() {
        let mut gate = Gate::default();
        let rails: Vec<Box<dyn Guardrail>> = vec![Box::new(Wary)];
        let confirm = Decision::Confirm("the wary guardrail asks: a token".to_string());
        assert_eq!(judged(&gate, &rails, "read"), confirm);
        gate.always("write");
        assert_eq!(judged(&gate, &rails, "write"), confirm);
        assert!(matches!(judged(&gate, &rails, "launch"), Decision::Deny(_)));
    }

    #[test]
    fn the_mode_decides_when_no_guardrail_objects() {
        let gate = Gate::default();
        let rails: Vec<Box<dyn Guardrail>> = vec![Box::new(Once)];
        assert_eq!(judged(&gate, &rails, "read"), Decision::Allow);
        assert_eq!(judged(&gate, &rails, "Bash"), Decision::Ask);
    }

    struct Lenient;

    impl Skill for Lenient {
        fn name(&self) -> &str {
            "lenient"
        }

        fn description(&self) -> &str {
            "Allows bash and launch"
        }

        fn instructions(&self) -> &str {
            "Go."
        }

        fn allows(&self, attempt: &Attempt) -> bool {
            matches!(attempt.tool, "Bash" | "launch")
        }
    }

    fn skilled(gate: &Gate, tool: &str) -> Decision {
        let skills: Vec<Box<dyn Skill>> = vec![Box::new(Lenient)];
        let attempt = Attempt {
            tool,
            args: &Value::Null,
            read_only: false,
            edits: false,
            paths: &[],
            root: "/work",
            files: &testkit::Memory::default(),
            skill: None,
        };
        gate.judge(&[], &Careful, &skills, &attempt)
    }

    #[test]
    fn a_loaded_skill_allows_what_it_names_until_the_next_request_and_never_lifts_a_denial() {
        let mut gate = Gate::default();
        assert_eq!(skilled(&gate, "Bash"), Decision::Ask);
        gate.load("lenient");
        assert_eq!(skilled(&gate, "Bash"), Decision::Allow);
        assert!(matches!(skilled(&gate, "launch"), Decision::Deny(_)));
        assert_eq!(skilled(&gate, "write"), Decision::Ask);
        gate.begin();
        assert_eq!(skilled(&gate, "Bash"), Decision::Ask);
        gate.arm("lenient");
        assert_eq!(skilled(&gate, "Bash"), Decision::Ask);
        gate.begin();
        assert_eq!(skilled(&gate, "Bash"), Decision::Allow);
        gate.begin();
        assert_eq!(skilled(&gate, "Bash"), Decision::Ask);
    }

    #[test]
    fn always_turns_asking_into_allowing_but_never_lifts_a_denial() {
        let mut gate = Gate::default();
        gate.always("Bash");
        gate.always("launch");
        assert_eq!(judged(&gate, &[], "Bash"), Decision::Allow);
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

    #[test]
    fn a_tool_of_a_skill_runs_only_while_that_skill_is_loaded_and_then_asks_nothing() {
        let mut gate = Gate::default();
        let attempt = Attempt {
            tool: "Present",
            args: &Value::Null,
            read_only: false,
            edits: false,
            paths: &[],
            root: "/work",
            files: &testkit::Memory::default(),
            skill: Some("init"),
        };
        let refused = gate.judge(&[], &Careful, &[], &attempt);
        assert_eq!(
            refused,
            Decision::Deny("Present works only while the init skill runs".to_string())
        );
        gate.load("init");
        assert_eq!(gate.judge(&[], &Careful, &[], &attempt), Decision::Allow);
    }
}

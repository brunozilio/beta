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

use super::Gate;
use json::Value;
use sdk::{Attempt, Decision, Mode, Skill};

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

fn judged(gate: &Gate, tool: &str) -> Decision {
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
    gate.judge(&Careful, &[], &attempt)
}

#[test]
fn the_mode_decides_what_no_skill_or_always_lifts() {
    let gate = Gate::default();
    assert_eq!(judged(&gate, "read"), Decision::Allow);
    assert_eq!(judged(&gate, "Bash"), Decision::Ask);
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
    gate.judge(&Careful, &skills, &attempt)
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
    assert_eq!(judged(&gate, "Bash"), Decision::Allow);
    assert!(matches!(judged(&gate, "launch"), Decision::Deny(_)));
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
    let refused = gate.judge(&Careful, &[], &attempt);
    assert_eq!(
        refused,
        Decision::Deny("Present works only while the init skill runs".to_string())
    );
    gate.load("init");
    assert_eq!(gate.judge(&Careful, &[], &attempt), Decision::Allow);
}

use super::Gate;
use json::Value;
use sdk::{Attempt, Decision, Skill};

fn attempt<'a>(tool: &'a str, skill: Option<&'a str>, files: &'a testkit::Memory) -> Attempt<'a> {
    Attempt {
        tool,
        args: &Value::Null,
        read_only: false,
        edits: false,
        paths: &[],
        root: "/work",
        files,
        skill,
    }
}

fn judged(gate: &Gate, tool: &str) -> Decision {
    let files = testkit::Memory::default();
    gate.judge(&[], &attempt(tool, None, &files))
}

#[test]
fn a_call_no_skill_or_always_lifts_is_asked_of_the_person() {
    let gate = Gate::default();
    assert_eq!(judged(&gate, "read"), Decision::Ask);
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
    let files = testkit::Memory::default();
    gate.judge(&skills, &attempt(tool, None, &files))
}

#[test]
fn a_loaded_skill_allows_what_it_names_until_the_next_request() {
    let mut gate = Gate::default();
    assert_eq!(skilled(&gate, "Bash"), Decision::Ask);
    gate.load("lenient");
    assert_eq!(skilled(&gate, "Bash"), Decision::Allow);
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
fn always_turns_asking_into_allowing() {
    let mut gate = Gate::default();
    gate.always("Bash");
    assert_eq!(judged(&gate, "Bash"), Decision::Allow);
    assert_eq!(judged(&gate, "launch"), Decision::Ask);
}

#[test]
fn a_tool_of_a_skill_runs_only_while_that_skill_is_loaded_and_then_asks_nothing() {
    let mut gate = Gate::default();
    let files = testkit::Memory::default();
    let attempt = attempt("Present", Some("init"), &files);
    let refused = gate.judge(&[], &attempt);
    assert_eq!(
        refused,
        Decision::Deny("Present works only while the init skill runs".to_string())
    );
    gate.load("init");
    assert_eq!(gate.judge(&[], &attempt), Decision::Allow);
}

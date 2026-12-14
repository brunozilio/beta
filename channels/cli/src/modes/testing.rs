use sdk::{Attempt, Decision};

pub fn decide(judged: fn(&Attempt) -> Decision, read_only: bool, edits: bool) -> Decision {
    let args = json::Value::Null;
    judged(&Attempt {
        tool: "t",
        args: &args,
        read_only,
        edits,
        paths: &[],
        root: "/work",
        files: &testkit::Memory::default(),
        skill: None,
    })
}

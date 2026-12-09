use json::Value;
use sdk::{Attempt, Decision, Mode};

pub fn decide(mode: &dyn Mode, read_only: bool, edits: bool) -> Decision {
    let args = Value::Null;
    mode.decide(&Attempt {
        tool: "t",
        args: &args,
        read_only,
        edits,
        paths: &[],
        root: "/work",
    })
}

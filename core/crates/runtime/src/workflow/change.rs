use json::Value;
use sdk::workflow::Diff;

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub before: Value,
    pub after: Value,
    pub diff: Diff,
}

impl Change {
    pub(crate) fn between(before: Value, after: Value) -> Change {
        Change {
            diff: Diff::between(&before, &after),
            before,
            after,
        }
    }
}

use crate::fold::fold;
use json::Value;
use sdk::{Definition, Diff, Entry};

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub before: Value,
    pub after: Value,
    pub diff: Diff,
}

pub fn between(
    definition: &Definition,
    history: &[Entry],
    before: usize,
    after: usize,
) -> Result<Change, String> {
    if before == 0 || before > after || after > history.len() {
        return Err(format!(
            "compare two points from 1 to {} with the first at or before the second; {before} and {after} are not",
            history.len()
        ));
    }
    let earlier = fold(definition, history.get(..before).unwrap_or_default())?.value();
    let later = fold(definition, history.get(..after).unwrap_or_default())?.value();
    Ok(Change {
        diff: Diff::between(&earlier, &later),
        before: earlier,
        after: later,
    })
}

#[cfg(test)]
mod tests;

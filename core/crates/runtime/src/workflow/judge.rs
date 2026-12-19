use crate::workflow::apply::choose;
use crate::workflow::names::{DEADLOCK, LIMIT};
use crate::workflow::state::{Cursor, Ending, Stage, State};
use json::Value;
use sdk::workflow::expr::lookup;
use sdk::workflow::{At, Definition, Failure, Kind};

pub(crate) fn judge(def: &Definition, state: &mut State) {
    if state.ending.is_some() || state.finished.is_some() {
        return;
    }
    if let Some(failure) = verdict(def, state) {
        state.end(Ending::Failed(failure));
    }
}

fn verdict(def: &Definition, state: &State) -> Option<Failure> {
    let value = state.value();
    let stuck = state
        .cursors
        .iter()
        .find_map(|cursor| stuck(def, state, cursor, &value));
    if stuck.is_some() {
        return stuck;
    }
    let joining = |cursor: &Cursor| cursor.stage == Stage::Joining;
    if state.cursors.iter().all(joining) {
        let at: Vec<&str> = state
            .cursors
            .iter()
            .map(|cursor| cursor.node.as_str())
            .collect();
        return Some(Failure::of_kind(
            DEADLOCK,
            format!(
                "no token can move and nothing is pending: {} wait for branches that will never join; check the joins",
                at.join(", ")
            ),
        ));
    }
    None
}

fn stuck(def: &Definition, state: &State, cursor: &Cursor, value: &Value) -> Option<Failure> {
    let node = def.node(&cursor.node)?;
    let moves = match (&cursor.stage, &node.kind) {
        (Stage::Done, _) => node.next.is_some(),
        (Stage::Failed { .. }, _) | (Stage::Entered, Kind::Branch { .. }) => true,
        _ => false,
    };
    if moves && state.transitions >= def.max_transitions {
        return Some(Failure::of_kind(
            LIMIT,
            format!(
                "the run reached max_transitions ({}) at {}; raise max_transitions or make the loop end sooner",
                def.max_transitions, node.id
            ),
        ));
    }
    match (&cursor.stage, &node.kind) {
        (Stage::Entered, Kind::Branch { cases, otherwise })
            if choose(cases, otherwise.as_deref(), value).is_none() =>
        {
            Some(Failure::new(format!(
                "branch {} has no case that holds and no otherwise; give it an otherwise",
                node.id
            )))
        }
        (Stage::Entered, Kind::Until { at }) if until(at, value).is_none() => {
            Some(Failure::new(format!(
                "until {} reads a time that is not a whole number of milliseconds since 1970; make the state hold one there",
                node.id
            )))
        }
        _ => None,
    }
}

pub(crate) fn until(at: &At, value: &Value) -> Option<i64> {
    match at {
        At::Time(time) => Some(*time),
        At::Path(path) => {
            let number = lookup(value, path)?.as_f64()?;
            let whole = number.is_finite()
                && number.fract() == 0.0
                && number.abs() <= 9_007_199_254_740_991.0;
            whole.then_some(number as i64)
        }
    }
}

#[cfg(test)]
mod tests;

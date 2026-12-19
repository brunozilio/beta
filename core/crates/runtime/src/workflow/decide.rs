use crate::workflow::apply::apply;
use crate::workflow::change::Change;
use crate::workflow::commands::{Command, commands};
use crate::workflow::derive::next_event;
use crate::workflow::fold::fold;
use crate::workflow::judge::judge;
use crate::workflow::state::{Cursor, Stage, State};
use json::Value;
use sdk::workflow::{Definition, Entry, Event, Kind, Outcome};

const MOST_EVENTS: usize = 1_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub record: Vec<Event>,
    pub commands: Vec<Command>,
    pub outcome: Option<Outcome>,
    pub state: Value,
    pub changes: Vec<Change>,
}

pub fn decide(
    definition: &Definition,
    run: &str,
    history: &[Entry],
    now: i64,
) -> Result<Decision, String> {
    let mut state = fold(definition, history)?;
    let reruns: Vec<Command> = commands(definition, run, &state, now)?
        .into_iter()
        .filter(Command::reruns)
        .collect();
    if !reruns.is_empty() {
        return Ok(Decision {
            record: Vec::new(),
            commands: reruns,
            outcome: None,
            state: state.value(),
            changes: Vec::new(),
        });
    }
    let mut record = Vec::new();
    let mut changes = Vec::new();
    loop {
        judge(definition, &mut state);
        let Some(event) = next_event(definition, &state, now) else {
            break;
        };
        apply(definition, &mut state, &event, now).map_err(|error| {
            format!(
                "the decider derived {} that does not fit its own state: {error}; report this with the journal",
                event.name()
            )
        })?;
        if matches!(event, Event::Transitioned { .. }) {
            let after = state.value();
            let before = std::mem::replace(&mut state.mark, after.clone());
            changes.push(Change::between(before, after));
        }
        record.push(event);
        if record.len() > MOST_EVENTS {
            return Err(format!(
                "the decider derived more than {MOST_EVENTS} events at once; lower max_transitions"
            ));
        }
    }
    let commands = commands(definition, run, &state, now)?;
    let outcome = outcome(definition, &state, &commands);
    Ok(Decision {
        record,
        commands,
        outcome,
        state: state.value(),
        changes,
    })
}

fn outcome(definition: &Definition, state: &State, commands: &[Command]) -> Option<Outcome> {
    if let Some(finished) = &state.finished {
        return Some(finished.clone());
    }
    if commands.iter().any(Command::advances) {
        return None;
    }
    Some(Outcome::Parked {
        wake: state.timers.iter().map(|timer| timer.at).min(),
        signals: awaited(definition, state),
    })
}

pub(crate) fn awaited(definition: &Definition, state: &State) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if state.frozen() {
        return names;
    }
    for cursor in &state.cursors {
        if let Some(name) = signal(definition, cursor)
            && !names.contains(name)
        {
            names.push(name.clone());
        }
    }
    names
}

pub(crate) fn signal<'a>(definition: &'a Definition, cursor: &Cursor) -> Option<&'a String> {
    let waits = matches!(cursor.stage, Stage::Entered | Stage::Waiting { .. });
    match &definition.node(&cursor.node)?.kind {
        Kind::Signal { name, .. } if waits => Some(name),
        _ => None,
    }
}

#[cfg(test)]
mod tests;

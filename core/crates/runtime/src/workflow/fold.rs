use crate::workflow::apply::{apply, enter};
use crate::workflow::judge::judge;
use crate::workflow::state::State;
use sdk::workflow::{Definition, Entry, Event};

pub fn fold(definition: &Definition, history: &[Entry]) -> Result<State, String> {
    let mut entries = history.iter();
    let first = entries.next().ok_or_else(|| {
        "the history is empty; a run's journal begins with WorkflowStarted, so start the run first"
            .to_string()
    })?;
    let mut state = begin(definition, first)?;
    let moved = |entry: &Entry| matches!(entry.event, Event::Transitioned { .. });
    let marked = history.iter().rposition(moved);
    for (index, entry) in entries.enumerate() {
        numbered(entry, index.saturating_add(2))?;
        apply(definition, &mut state, &entry.event, entry.at)
            .map_err(|error| unfit(definition, entry, &error))?;
        if marked == Some(index.saturating_add(1)) {
            state.mark = state.value();
        }
    }
    judge(definition, &mut state);
    Ok(state)
}

fn begin(definition: &Definition, entry: &Entry) -> Result<State, String> {
    numbered(entry, 1)?;
    let Event::WorkflowStarted {
        name,
        version,
        input,
        ..
    } = &entry.event
    else {
        return Err(format!(
            "the history begins with {} instead of WorkflowStarted; the journal is corrupt",
            entry.event.name()
        ));
    };
    if *name != definition.name || *version != definition.version {
        return Err(format!(
            "the history is a run of {name} version {version}; decide it with that definition, not {} version {}",
            definition.name, definition.version
        ));
    }
    let mut state = State::new(name, *version, input);
    enter(definition, &mut state, 0, &definition.start, None)
        .map_err(|error| unfit(definition, entry, &error))?;
    Ok(state)
}

fn numbered(entry: &Entry, expected: usize) -> Result<(), String> {
    if u64::try_from(expected).ok() != Some(entry.seq) {
        return Err(format!(
            "entry {} ({}) should be numbered {expected}; the journal is corrupt or out of order",
            entry.seq,
            entry.event.name()
        ));
    }
    Ok(())
}

fn unfit(definition: &Definition, entry: &Entry, error: &str) -> String {
    format!(
        "entry {} ({}) does not fit {} version {}: {error}; the journal is corrupt or was written by another definition, so decide it with the one that wrote it",
        entry.seq,
        entry.event.name(),
        definition.name,
        definition.version
    )
}

#[cfg(test)]
mod tests;

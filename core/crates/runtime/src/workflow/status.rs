use crate::workflow::decide::signal;
use crate::workflow::fold::fold;
use crate::workflow::state::{Cursor, Stage, State};
use sdk::workflow::{Definition, Entry, Outcome, Phase, Status, Token, Waiting};

pub fn status(definition: &Definition, history: &[Entry], run: &str) -> Result<Status, String> {
    let state = fold(definition, history)?;
    let tokens: Vec<Token> = state
        .cursors
        .iter()
        .filter(|_| state.finished.is_none())
        .map(|cursor| token(definition, &state, cursor))
        .collect();
    Ok(Status {
        run: run.to_string(),
        workflow: state.workflow.clone(),
        version: state.version,
        phase: phase(&state, &tokens),
        state: state.value(),
        tokens,
        transitions: state.transitions,
    })
}

fn phase(state: &State, tokens: &[Token]) -> Phase {
    match &state.finished {
        Some(Outcome::Completed(_)) => return Phase::Completed,
        Some(Outcome::Failed(_)) => return Phase::Failed,
        Some(Outcome::Cancelled) => return Phase::Cancelled,
        _ => {}
    }
    if state.frozen() {
        return Phase::Compensating;
    }
    let busy = |token: &Token| matches!(token.waiting, Waiting::Ready | Waiting::Step);
    if tokens.iter().any(busy) {
        Phase::Running
    } else {
        Phase::Parked
    }
}

fn token(definition: &Definition, state: &State, cursor: &Cursor) -> Token {
    let timer = |id: &str| {
        let found = state.timers.iter().find(|timer| timer.id == id);
        found.map_or(Waiting::Ready, |timer| Waiting::Timer(timer.at))
    };
    let (attempt, waiting) = match &cursor.stage {
        Stage::Ready { attempt } => (*attempt, Waiting::Ready),
        Stage::Running { attempt, .. } => (*attempt, Waiting::Step),
        Stage::Backoff {
            failed,
            timer: None,
        } => (*failed, Waiting::Ready),
        Stage::Backoff {
            failed,
            timer: Some(id),
        } => (*failed, timer(id)),
        Stage::Child { run } => (0, Waiting::Child(run.clone())),
        Stage::Joining => (0, Waiting::Join),
        Stage::Waiting { timer: id } => match signal(definition, cursor) {
            Some(name) => (0, Waiting::Signal(name.clone())),
            None => (0, timer(id)),
        },
        Stage::Entered => match signal(definition, cursor) {
            Some(name) => (0, Waiting::Signal(name.clone())),
            None => (0, Waiting::Ready),
        },
        Stage::Done | Stage::Failed { .. } => (0, Waiting::Ready),
    };
    Token {
        node: cursor.node.clone(),
        visit: cursor.visit,
        attempt,
        waiting,
    }
}

#[cfg(test)]
mod tests;

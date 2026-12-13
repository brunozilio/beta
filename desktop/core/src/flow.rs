//! The line of the task's flow (presentation.html): which stage the session
//! is in and whose turn it is, read from the skills it loaded and the gate
//! that waits. Until the beta reports its stage (a `Show::Stage` that does
//! not exist yet), this reading is the desktop's own.

use crate::front::Pending;
use crate::transcript::{Item, Transcript};

pub const STAGES: [(&str, &str, &str); 8] = [
    ("story", "História", "PO"),
    ("spec", "Spec", "dev"),
    ("scenarios", "Cenários", "QA"),
    ("implement", "Implementação", "agente"),
    ("review", "Revisão", "agentes"),
    ("deliver", "PR", "dev"),
    ("release", "Release", "dev"),
    ("validate", "Validação", "QA"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Done,
    Current,
    Waiting,
    Ahead,
}

fn skill(summary: &str) -> Option<&str> {
    summary.strip_prefix("Skill(")?.strip_suffix(')')
}

/// The stage of every step, or nothing when the session follows no task.
pub fn stages(
    transcript: &Transcript,
    waiting: Option<&Pending>,
) -> Vec<(&'static str, &'static str, State)> {
    let reached = transcript
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Call(call) => skill(&call.summary),
            _ => None,
        })
        .filter_map(|name| STAGES.iter().position(|(skill, _, _)| *skill == name))
        .max();
    let Some(reached) = reached else {
        return Vec::new();
    };
    let gate = matches!(waiting, Some(Pending::Review { .. } | Pending::Ask { .. }));
    STAGES
        .iter()
        .enumerate()
        .map(|(at, (_, name, owner))| {
            let state = match at.cmp(&reached) {
                std::cmp::Ordering::Less => State::Done,
                std::cmp::Ordering::Equal if gate => State::Waiting,
                std::cmp::Ordering::Equal => State::Current,
                std::cmp::Ordering::Greater => State::Ahead,
            };
            (*name, *owner, state)
        })
        .collect()
}

/// The cost of every turn, read from the note the engine prints after it.
pub fn costs(transcript: &Transcript) -> Vec<f64> {
    transcript
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => cost(note),
            _ => None,
        })
        .collect()
}

pub fn cost(note: &str) -> Option<f64> {
    note.split(" · ")
        .find_map(|part| part.trim().strip_prefix('$'))
        .and_then(|amount| amount.parse().ok())
}

#[cfg(test)]
mod tests;

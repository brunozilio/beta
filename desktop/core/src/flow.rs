//! The line of the task's flow (presentation.html): which stage the session
//! is in and whose turn it is. The engine reports every skill it loads
//! (`Show::Stage`); a session replayed from before that reads the Skill calls.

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
    let reported = transcript.stages.iter().map(|(skill, _)| skill.as_str());
    let called = transcript.items.iter().filter_map(|item| match item {
        Item::Call(call) => skill(&call.summary),
        _ => None,
    });
    let named: Vec<&str> = match transcript.stages.is_empty() {
        true => called.collect(),
        false => reported.collect(),
    };
    let reached = named
        .into_iter()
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

/// What the latest step of the flow was given, such as the task key.
pub fn task(transcript: &Transcript) -> Option<&str> {
    transcript
        .stages
        .iter()
        .rev()
        .find(|(skill, args)| {
            !args.trim().is_empty() && STAGES.iter().any(|(each, _, _)| each == skill)
        })
        .map(|(_, args)| args.trim())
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

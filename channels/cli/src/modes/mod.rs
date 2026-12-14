mod accept_edits;
mod bypass;
mod default;
mod judge;
mod plan;
#[cfg(test)]
mod testing;

pub use judge::{Current, judge};
use sdk::{Attempt, Decision, Mode};

type Judged = fn(&Attempt) -> Decision;

const JUDGES: [Judged; 4] = [
    default::judged,
    accept_edits::judged,
    plan::judged,
    bypass::judged,
];

pub fn all() -> Vec<Box<dyn Mode>> {
    vec![
        Box::new(default::Default),
        Box::new(accept_edits::AcceptEdits),
        Box::new(plan::Plan),
        Box::new(bypass::Bypass),
    ]
}

#[cfg(test)]
mod tests;

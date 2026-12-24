mod accept_edits;
mod always;
mod bypass;
mod contained;
mod default;
mod judge;
mod leaving;
mod plan;
#[cfg(test)]
mod testing;
mod told;

pub use always::{Always, scope};
pub use contained::Contained;
pub use judge::{Current, judge};
use sdk::{Attempt, Decision};
pub use told::told;

type Judged = fn(&Attempt) -> Decision;

const JUDGES: [Judged; 4] = [
    default::judged,
    accept_edits::judged,
    plan::judged,
    bypass::judged,
];

pub const KEY: &str = "mode";

pub trait Mode: Send + Sync {
    fn name(&self) -> &'static str;

    fn instructions(&self) -> &'static str {
        ""
    }
}

pub fn all() -> Vec<Box<dyn Mode>> {
    vec![
        Box::new(default::Default),
        Box::new(accept_edits::AcceptEdits),
        Box::new(plan::Plan),
        Box::new(bypass::Bypass),
    ]
}

pub fn listed() -> Vec<&'static str> {
    all().iter().map(|mode| mode.name()).collect()
}

pub fn named(name: &str) -> Result<usize, String> {
    let names = listed();
    names.iter().position(|each| *each == name).ok_or_else(|| {
        format!(
            "there is no permission mode named {name}; use one of: {}",
            names.join(", ")
        )
    })
}

#[cfg(test)]
mod tests;

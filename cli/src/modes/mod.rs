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

pub use always::{Always, relayed_path, remember_relayed, scope};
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

    fn footer(&self) -> &'static str;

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

pub fn listed() -> Vec<(&'static str, &'static str)> {
    let all = all();
    all.iter()
        .map(|mode| (mode.name(), mode.footer()))
        .collect()
}

pub fn named(name: &str) -> Result<usize, String> {
    let all = all();
    let names: Vec<&str> = all.iter().map(|mode| mode.name()).collect();
    names.iter().position(|each| *each == name).ok_or_else(|| {
        format!(
            "there is no permission mode named {name}; use one of: {}",
            names.join(", ")
        )
    })
}

#[cfg(test)]
mod tests;

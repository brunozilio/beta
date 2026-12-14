mod accept_edits;
mod bypass;
mod default;
mod plan;

use sdk::Mode;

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

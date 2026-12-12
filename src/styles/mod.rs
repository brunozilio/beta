mod concise;
mod explanatory;
mod learning;
mod proactive;

use sdk::Style;

pub fn all() -> Vec<Box<dyn Style>> {
    vec![
        Box::new(concise::Concise),
        Box::new(proactive::Proactive),
        Box::new(explanatory::Explanatory),
        Box::new(learning::Learning),
    ]
}

#[cfg(test)]
mod tests;

use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::styles;
use sys::tr;

pub struct Style;

impl Command for Style {
    fn name(&self) -> &'static str {
        "style"
    }

    fn description(&self) -> &'static str {
        tr!("choose how the agent answers: concise, proactive, explanatory, learning")
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let styles = styles::listed(app).into_iter();
        Some(
            styles
                .map(|(name, about)| Entry::new(name, about))
                .collect(),
        )
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        styles::open(app, args.trim())
    }
}

use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::metrics;
use words::tr;

pub struct Metrics;

impl Command for Metrics {
    fn name(&self) -> &'static str {
        "metrics"
    }

    fn description(&self) -> &'static str {
        tr!(
            "show how the agent works across sessions: tokens, tools, tasks, pull requests and code; /metrics 7d, all or session"
        )
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&metrics::PERIODS))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        metrics::show(app, args)
    }
}

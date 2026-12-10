use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::config;

pub struct Config;

impl Command for Config {
    fn name(&self) -> &'static str {
        "config"
    }

    fn description(&self) -> &'static str {
        "change the settings: the language the agent replies in, output style, advisor, suggestions, insights"
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(vec![Entry::new(
            "language",
            "the language the agent replies in: /config language Portuguese, or default",
        )])
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        config::open(app, args.trim())
    }
}

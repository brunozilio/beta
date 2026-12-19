use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::config;
use words::tr;

pub struct Config;

impl Command for Config {
    fn name(&self) -> &'static str {
        "config"
    }

    fn description(&self) -> &'static str {
        tr!("change the settings: language, output style, advisor, suggestions, insights")
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(vec![Entry::new(
            "language",
            tr!(
                "the language of the screen and of the agent's replies: /config language Portuguese, or default"
            ),
        )])
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        config::open(app, args.trim())
    }
}

use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::plugins;
use words::tr;

pub struct Plugins;

impl Command for Plugins {
    fn name(&self) -> &'static str {
        "plugins"
    }

    fn description(&self) -> &'static str {
        tr!("see, install and remove plugins: AI providers, connectors, remote control, relay")
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(vec![
            Entry::new(
                "install",
                tr!("install a plugin from GitHub, a git address or a folder"),
            ),
            Entry::new("update", tr!("update a plugin to its latest release")),
            Entry::new("remove", tr!("remove an installed plugin")),
        ])
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        plugins::handle(app, args.trim())
    }
}

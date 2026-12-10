use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::connectors;

const ACTIONS: [&str; 2] = ["add", "remove"];

pub struct Connector;

impl Command for Connector {
    fn name(&self) -> &'static str {
        "connector"
    }

    fn description(&self) -> &'static str {
        "list the connected services and connect a known service or an MCP server: /connector add <name> [url] [TOKEN_VARIABLE]"
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&ACTIONS))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        connectors::handle(app, args)
    }
}

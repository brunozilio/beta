use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::console::Entry;
use crate::views::connectors;
use words::tr;

const ACTIONS: [&str; 2] = ["add", "remove"];

pub struct Tools;

impl Command for Tools {
    fn name(&self) -> &'static str {
        "tools"
    }

    fn description(&self) -> &'static str {
        tr!(
            "list the connected services and connect a known service or an MCP server: /tools add <name> [url] [TOKEN_VARIABLE]"
        )
    }

    fn arguments(&self, _app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        Some(plain(&ACTIONS))
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        connectors::handle(app, args)
    }
}

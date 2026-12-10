use super::Command;
use super::menu::plain;
use crate::app::App;
use crate::views::connectors;
use std::io::Write;
use ui::editor::MenuEntry;

const ACTIONS: [&str; 2] = ["add", "remove"];

pub struct Connector;

impl<W: Write + Send> Command<W> for Connector {
    fn name(&self) -> &'static str {
        "connector"
    }

    fn description(&self) -> &'static str {
        "list the connected services and connect a known service or an MCP server: /connector add <name> [url] [TOKEN_VARIABLE]"
    }

    fn arguments(&self, _app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        Some(plain(&ACTIONS))
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        connectors::handle(app, args)
    }
}

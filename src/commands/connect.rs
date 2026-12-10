use super::Command;
use super::menu::entry;
use crate::app::App;
use crate::views::providers;
use std::io::Write;
use ui::editor::MenuEntry;

pub struct Connect;

impl<W: Write + Send> Command<W> for Connect {
    fn name(&self) -> &'static str {
        "connect"
    }

    fn description(&self) -> &'static str {
        "connect or disconnect a provider: /connect <provider> signs in, /connect <provider> key asks for an API key, /connect <provider> off disconnects"
    }

    fn arguments(&self, app: &App<'_, W>, _models: &[String]) -> Option<Vec<MenuEntry>> {
        let providers = app.session.providers();
        let entries = providers
            .iter()
            .map(|each| entry(each.info.id, each.info.label));
        Some(entries.collect())
    }

    fn run(&self, app: &mut App<'_, W>, args: &str) -> Result<(), String> {
        providers::handle(app, args)
    }
}

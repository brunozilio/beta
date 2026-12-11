use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::providers;
use sys::tr;

pub struct Connect;

impl Command for Connect {
    fn name(&self) -> &'static str {
        "connect"
    }

    fn description(&self) -> &'static str {
        tr!(
            "connect or disconnect a provider: /connect <provider> signs in, /connect <provider> key asks for an API key, /connect <provider> off disconnects"
        )
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let providers = app.session.providers();
        let entries = providers
            .iter()
            .map(|each| Entry::new(each.info.id, each.info.label));
        Some(entries.collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        providers::handle(app, args)
    }
}

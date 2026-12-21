use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::providers;
use words::tr;

pub struct Provider;

impl Command for Provider {
    fn name(&self) -> &'static str {
        "provider"
    }

    fn description(&self) -> &'static str {
        tr!(
            "connect or disconnect a provider: /provider <provider> signs in, /provider <provider> key asks for an API key, /provider <provider> off disconnects"
        )
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let providers = app.signins.listed();
        let entries = providers
            .iter()
            .map(|each| Entry::new(each.info.id, each.info.label));
        Some(entries.collect())
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        providers::handle(app, args)
    }
}

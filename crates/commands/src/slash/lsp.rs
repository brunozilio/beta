use super::Command;
use crate::app::App;
use crate::console::Entry;
use crate::views::lsp;

pub struct Lsp;

impl Command for Lsp {
    fn name(&self) -> &'static str {
        "lsp"
    }

    fn description(&self) -> &'static str {
        "install or remove the bundled language servers: /lsp <language>, /lsp remove <language>"
    }

    fn arguments(&self, app: &App<'_>, _models: &[String]) -> Option<Vec<Entry>> {
        let bundles = app.languages.bundles.iter();
        let mut listed: Vec<Entry> = bundles
            .map(|bundle| Entry::new(bundle.language, bundle.label))
            .collect();
        listed.push(Entry::new("remove", "remove an installed server"));
        Some(listed)
    }

    fn run(&self, app: &mut App<'_>, args: &str) -> Result<(), String> {
        lsp::handle(app, args)
    }
}

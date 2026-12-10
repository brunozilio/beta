use super::registry;
use crate::app::App;
use crate::screen::lock;
use std::io::Write;
use ui::editor::MenuEntry;

pub fn entry(name: &str, description: &str) -> MenuEntry {
    MenuEntry {
        name: name.to_string(),
        description: description.to_string(),
    }
}

pub fn plain(names: &[&str]) -> Vec<MenuEntry> {
    names.iter().map(|name| entry(name, "")).collect()
}

pub fn menus<W: Write + Send>(app: &App<'_, W>, models: &[String]) {
    let commands = registry::all::<W>();
    let skills = app.session.skills();
    let listed = commands
        .iter()
        .map(|command| entry(command.name(), command.description()));
    let skilled = skills.iter().map(|(name, about)| entry(name, about));
    let menu = listed.chain(skilled).collect();
    let arguments = commands
        .iter()
        .filter_map(|command| {
            let entries = command.arguments(app, models)?;
            Some((command.name().to_string(), entries))
        })
        .collect();
    let mut term = lock(&app.ui);
    term.set_menu(menu);
    term.set_arguments(arguments);
}

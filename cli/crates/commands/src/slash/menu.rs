use super::registry;
use crate::app::App;
use crate::console::Entry;

pub fn plain(names: &[&str]) -> Vec<Entry> {
    names.iter().map(|name| Entry::new(name, "")).collect()
}

pub fn listed(models: &[sdk::Model]) -> Vec<Entry> {
    let each = |model: &sdk::Model| {
        let about = model.description.as_deref().unwrap_or_default();
        Entry::new(&model.id, &words::translate(about))
    };
    models.iter().map(each).collect()
}

pub fn menus(app: &App<'_>, models: &[Entry]) {
    let commands = registry::all();
    let skills = app.session.skills();
    let listed = commands
        .iter()
        .map(|command| Entry::new(command.name(), command.description()));
    let skilled: Vec<Entry> = skills
        .iter()
        .map(|(name, about)| Entry::new(name, &words::translate(about)))
        .collect();
    let agents = app.session.agents();
    let agents = agents
        .iter()
        .map(|(name, about)| Entry::new(name, &words::translate(about)))
        .collect();
    let flows = app.workflows.workflows.iter().map(|each| {
        let about = match each.hint.is_empty() {
            true => each.description.clone(),
            false => format!("{} {}", each.hint, each.description),
        };
        Entry::new(&each.name, &about)
    });
    let menu = listed.chain(skilled.iter().cloned()).chain(flows).collect();
    let arguments = commands
        .iter()
        .filter_map(|command| {
            let entries = command.arguments(app, models)?;
            Some((command.name().to_string(), entries))
        })
        .collect();
    app.console.menu(menu, arguments);
    app.console.mentions(agents, skilled);
}

#[cfg(test)]
mod tests;

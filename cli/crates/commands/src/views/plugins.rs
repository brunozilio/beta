use crate::app::App;
use crate::plugins::Plugged;
use crate::slash::back;
use words::tr;

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let (verb, rest) = args.split_once(' ').unwrap_or((args, ""));
    match (verb, rest.trim()) {
        ("" | "list", _) => open(app),
        ("install", "") => Err(tr!("Name where the plugin comes from: /plugins install <owner/repo>[/plugin][@tag], an https:// git address or a folder").to_string()),
        ("install", from) => install(app, from),
        ("update", "") => Err(tr!("Name the plugin to update: /plugins update <name>").to_string()),
        ("update", name) => update(app, name),
        ("remove", "") => Err(tr!("Name the plugin to remove: /plugins remove <name>").to_string()),
        ("remove", name) => remove(app, name),
        _ => Err(tr!("Use /plugins to see the installed plugins, /plugins install <owner/repo>[/plugin][@tag] to install one, /plugins update <name> to bring one to its latest release, or /plugins remove <name> to remove one.").to_string()),
    }
}

fn install(app: &mut App, from: &str) -> Result<(), String> {
    let mut found = None;
    let plugins = app.plugins;
    app.console
        .loading(tr!("Plugins"), tr!("Installing the plugin"), &mut || {
            found = Some(plugins.install(from))
        })?;
    let plugged = found.unwrap_or_else(|| Err(tr!("The plugin was not installed.").to_string()))?;
    app.console.brief(&tr!(
        "Installed the plugin {} {}; restart the program to use it.",
        plugged.name,
        plugged.version
    ))
}

fn update(app: &mut App, name: &str) -> Result<(), String> {
    let mut found = None;
    let plugins = app.plugins;
    app.console
        .loading(tr!("Plugins"), tr!("Updating the plugin"), &mut || {
            found = Some(plugins.update(name))
        })?;
    let plugged = found.unwrap_or_else(|| Err(tr!("The plugin was not updated.").to_string()))?;
    app.console.brief(&tr!(
        "Updated the plugin {} to {}; restart the program to use it.",
        plugged.name,
        plugged.version
    ))
}

fn remove(app: &mut App, name: &str) -> Result<(), String> {
    app.plugins.remove(name)?;
    app.console.brief(&tr!(
        "Removed the plugin {}; it stops at the next start of the program.",
        name
    ))
}

pub fn line(plugged: &Plugged) -> String {
    let state = match (&plugged.problem, plugged.offers.as_slice()) {
        (Some(problem), _) => words::translate(problem),
        (None, []) => tr!("installed; starts with the program").to_string(),
        (None, offers) => tr!("offers {}", offers.join(", ")),
    };
    format!(
        "{} {}  {} · {state}",
        plugged.name,
        plugged.version,
        words::translate(&plugged.description)
    )
}

fn open(app: &mut App) -> Result<(), String> {
    let installed = app.plugins.installed();
    if installed.is_empty() {
        return app.console.brief(tr!(
            "No plugin is installed; /plugins install <owner/repo> installs one"
        ));
    }
    let mut labels: Vec<String> = installed.iter().map(line).collect();
    labels.push(back().to_string());
    let shown: Vec<&str> = labels.iter().map(String::as_str).collect();
    let picked = app.console.pick(tr!("Plugins"), &shown)?;
    let Some((plugged, label)) = picked.and_then(|at| installed.get(at).zip(labels.get(at))) else {
        return Ok(());
    };
    let choices = [tr!("Remove this plugin"), back()];
    match app
        .console
        .choose(&plugged.name, &[label.as_str()], &choices)?
    {
        Some(0) => remove(app, &plugged.name),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;

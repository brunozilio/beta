use crate::app::App;
use crate::plugins::Plugged;
use crate::slash::back;
use sys::tr;

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let (verb, rest) = args.split_once(' ').unwrap_or((args, ""));
    match (verb, rest.trim()) {
        ("", _) => open(app),
        ("install", "") => Err(tr!("Name the folder that holds the plugin: /plugins install <folder>").to_string()),
        ("install", from) => install(app, from),
        ("remove", "") => Err(tr!("Name the plugin to remove: /plugins remove <name>").to_string()),
        ("remove", name) => remove(app, name),
        _ => Err(tr!("Use /plugins to see the installed plugins, /plugins install <folder> to install one, or /plugins remove <name> to remove one.").to_string()),
    }
}

fn install(app: &mut App, from: &str) -> Result<(), String> {
    let plugged = app.plugins.install(from)?;
    app.console.brief(&tr!(
        "Installed the plugin {} {}; restart the program to use it.",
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
        (Some(problem), _) => sys::words::translate(problem),
        (None, []) => tr!("installed; starts with the program").to_string(),
        (None, offers) => tr!("offers {}", offers.join(", ")),
    };
    format!(
        "{} {}  {} · {state}",
        plugged.name,
        plugged.version,
        sys::words::translate(&plugged.description)
    )
}

fn open(app: &mut App) -> Result<(), String> {
    let installed = app.plugins.installed();
    if installed.is_empty() {
        return app.console.brief(tr!(
            "No plugin is installed; /plugins install <folder> installs one"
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
mod tests {
    use super::line;
    use crate::plugins::Plugged;

    #[test]
    fn a_plugin_line_says_what_it_offers_or_what_went_wrong() {
        let mut plugged = Plugged {
            name: "providers".into(),
            version: "1.0.0".into(),
            description: "More AI providers".into(),
            offers: vec!["claude".into(), "openai".into()],
            problem: None,
        };
        assert_eq!(
            line(&plugged),
            "providers 1.0.0  More AI providers · offers claude, openai"
        );
        plugged.problem = Some("it did not start".into());
        assert!(line(&plugged).ends_with("· it did not start"));
    }
}

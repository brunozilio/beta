use crate::app::App;
use words::tr;

pub fn handle(app: &mut App, args: &str) -> Result<(), String> {
    let (verb, rest) = args.split_once(' ').unwrap_or((args, ""));
    match verb {
        "stop" => stop(app, rest.trim()),
        named => open(app, named),
    }
}

pub fn chosen(pages: &[String], named: &str) -> Result<String, String> {
    if !named.is_empty() {
        return match pages.iter().any(|page| page == named) {
            true => Ok(named.to_string()),
            false => Err(tr!(
                "No installed plugin named {} serves a web page; /web without a name opens the one that does.",
                named
            )),
        };
    }
    match pages {
        [] => Err(tr!("No installed plugin serves a web page; install one that does with /plugins install <owner/repo>.").to_string()),
        [only] => Ok(only.clone()),
        _ => Err(tr!(
            "Several plugins serve a web page: {}. Name one: /web <plugin>.",
            pages.join(", ")
        )),
    }
}

fn open(app: &mut App, named: &str) -> Result<(), String> {
    let plugin = chosen(&app.plugins.pages(), named)?;
    let plugins = app.plugins;
    let folder = app.host.root.clone();
    let mut found = None;
    app.console
        .loading(tr!("Web"), tr!("Starting the web page"), &mut || {
            found = Some(plugins.page(&plugin, &folder))
        })?;
    let address = found.unwrap_or_else(|| Err(tr!("The web page did not start.").to_string()))?;
    let opened = app.host.lent.browser.open(&address, None);
    app.console
        .brief(&tr!("The web page of {} is on {}", plugin, address))?;
    match opened {
        Ok(()) => Ok(()),
        Err(problem) => app.console.notice(&problem),
    }
}

fn stop(app: &mut App, named: &str) -> Result<(), String> {
    let plugin = chosen(&app.plugins.pages(), named)?;
    match app.plugins.close_page(&plugin)? {
        true => app
            .console
            .brief(&tr!("Stopped the web page of {}.", plugin)),
        false => app
            .console
            .notice(&tr!("The web page of {} was not running.", plugin)),
    }
}

#[cfg(test)]
mod tests;

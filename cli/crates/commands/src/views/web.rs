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

fn shown(address: &str) -> &str {
    let bare = address.split('#').next().unwrap_or(address);
    bare.trim_end_matches('/')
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
        .brief(&tr!("The web page of {} is on {}", plugin, shown(&address)))?;
    match opened {
        Ok(()) => Ok(()),
        Err(_) => unopened(app, &address),
    }
}

fn port(address: &str) -> Option<u16> {
    let host = address.split("://").nth(1)?.split('/').next()?;
    host.rsplit_once(':')?.1.parse().ok()
}

fn unopened(app: &App, address: &str) -> Result<(), String> {
    let tunnel = port(address).map(|port| {
        tr!(
            "From another computer, run this there first: ssh -L {0}:localhost:{0} <this server>",
            port
        )
    });
    let mut body = vec![
        tr!("Could not open a browser here. Open this address:"),
        address,
    ];
    body.extend(tunnel.as_deref());
    let choices = [tr!("Copy link"), tr!("Close")];
    match app.console.choose(tr!("Web"), &body, &choices)? {
        Some(0) => app.console.copy(address),
        _ => Ok(()),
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

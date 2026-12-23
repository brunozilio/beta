mod board;
mod browsers;
mod company;
mod directory;
mod documents;
mod gauges;
mod idp;
mod kept;
mod ledger;
mod pages;
mod people;
mod settings;
mod site;
mod updates;

pub use board::lends;
pub use pages::Paged;
pub use settings::{page, team};
pub use site::{Served, remember};

use crate::app::sandbox;
use crate::trail::by_hand;
use builtin::store::Store;
use json::Value;
use remote::process;
use sdk::ports::Browser;
use std::io::Write;
use std::path::Path;
use words::tr;

const WEB: &str = "web";
const SERVER: &str = "server";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    Open,
    Stop,
    Server,
    Url(String),
}

fn help() -> String {
    tr!(
        "{0} web opens the sessions of this computer in the browser, and {0} web stop closes that page; {0} server runs the same in the foreground, for a machine that only serves, and {0} server url https://<domain> sets the address people open.",
        sys::brand::name()
    )
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [WEB] => Ok(Some(Asked::Open)),
        [WEB, "stop"] => Ok(Some(Asked::Stop)),
        [SERVER] => Ok(Some(Asked::Server)),
        [SERVER, "url", url] if url.starts_with("https://") => {
            Ok(Some(Asked::Url((*url).to_string())))
        }
        [WEB | SERVER, ..] => Err(help()),
        _ => Ok(None),
    }
}

fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn confine(home: &str) -> Result<(), String> {
    let (store, _) = crate::app::machine::stores(home);
    let user = store.config()?.unwrap_or(Value::Null);
    if let Some(confined) = sandbox::served(&user) {
        store.save_config(&confined)?;
        say(tr!(
            "The agent's commands now run in Docker; \"sandbox\": \"off\" in config.json turns that off."
        ));
    }
    Ok(())
}

pub fn run(asked: Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let path = Path::new(&home);
    match asked {
        Asked::Open => {
            process::ensure(path)?;
            let address = remote::web(path, true)?;
            by_hand(path, "web open", &[]);
            say(&tr!("Open this once, within two minutes: {}", address));
            let _ = local::browser::Browser.open(&address, None);
        }
        Asked::Stop => {
            site::remember(path, false)?;
            if remote::running(path) {
                remote::web(path, false)?;
            }
            by_hand(path, "web stop", &[]);
            say(tr!("The sessions are no longer on the web."));
        }
        Asked::Url(url) => {
            local::private_folder(path)?;
            let (store, _) = crate::app::machine::stores(&home);
            let user = store.config()?.unwrap_or(Value::Null);
            store.save_config(&settings::published(user, &url))?;
            by_hand(path, "server url", &[("value", &url)]);
            say(&tr!(
                "People open this server at {}; restart it to use the address.",
                url
            ));
        }
        Asked::Server => {
            local::private_folder(path)?;
            site::remember(path, true)?;
            confine(&home)?;
            by_hand(path, "server start", &[]);
            if remote::running(path) {
                remote::stop(path)?;
            }
            return crate::app::phone::daemon(&home, true);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

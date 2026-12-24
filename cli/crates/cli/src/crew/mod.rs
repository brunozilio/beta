mod errand;
mod signed;

use remote::files;
use signed::Signed;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use words::tr;
use worker::program::{News, Worker, runtime};

const WORKER: &str = "worker";
const RUN: &str = "run";
const KEY: &str = "--key";
const NAMES: usize = 60;
const ID: usize = 16;

pub enum Asked {
    Connect(String, Option<String>),
    Resume,
    Disconnect,
}

fn help() -> String {
    tr!(
        "{0} worker connect <address> makes this machine a worker of that server: it signs in through the browser and runs the commands of its tasks in containers until you stop it; with --key <API key>, or the key in {1}, it opens no browser, as on a server; {0} worker goes on with the server it already knows; {0} worker disconnect forgets it.",
        sys::brand::name(),
        variable()
    )
}

fn variable() -> String {
    sys::brand::variable("KEY")
}

pub fn carried() -> Option<u8> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [first, second, words @ ..] = args.as_slice() else {
        return None;
    };
    if first != WORKER || second != RUN {
        return None;
    }
    let status = errand::read(words).map_or_else(
        |why| {
            said(&why);
            1
        },
        |errand| errand.run(),
    );
    Some(u8::try_from(status).unwrap_or(1))
}

fn address(given: &str) -> Result<String, String> {
    let given = given.trim().trim_end_matches('/');
    let whole = match given.contains("://") {
        true => given.to_string(),
        false => format!("https://{given}"),
    };
    let safe = builtin::tools::connector::oauth::safe(&whole);
    let bare = whole.splitn(4, '/').nth(3).is_none();
    match safe && bare && whole.len() > "https://".len() {
        true => Ok(whole),
        false => Err(tr!(
            "{} is not the address of a server; give it as https://beta.example.com",
            given
        )),
    }
}

pub fn asked(args: &[String]) -> Result<Option<Asked>, String> {
    let [first, rest @ ..] = args else {
        return Ok(None);
    };
    if first != WORKER {
        return Ok(None);
    }
    let words: Vec<&str> = rest.iter().map(String::as_str).collect();
    let given = std::env::var(variable()).ok();
    let given = given.filter(|key| !key.trim().is_empty());
    match words.as_slice() {
        [] => Ok(Some(Asked::Resume)),
        ["connect", at] => Ok(Some(Asked::Connect(address(at)?, given))),
        ["connect", at, KEY, key] => {
            Ok(Some(Asked::Connect(address(at)?, Some((*key).to_string()))))
        }
        ["disconnect"] => Ok(Some(Asked::Disconnect)),
        _ => Err(help()),
    }
}

fn said(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn news(news: News) {
    said(&match news {
        News::Connected(address) => tr!("Connected to {}", address),
        News::Away(address, why) => tr!("Cannot reach {}, trying again: {}", address, why),
    });
}

fn named() -> String {
    let asked = |program: &str, words: &[&str]| {
        let ran = std::process::Command::new(program).args(words).output();
        let told = ran.ok().filter(|ran| ran.status.success())?;
        let name = String::from_utf8_lossy(&told.stdout).trim().to_string();
        (!name.is_empty()).then_some(name)
    };
    let own = asked("scutil", &["--get", "ComputerName"]);
    let name = own.or_else(|| asked("hostname", &[]));
    let name = name.unwrap_or_else(|| WORKER.to_string());
    name.chars().take(NAMES).collect()
}

fn works(home: &Path, signed: Signed) -> Result<(), String> {
    let runtime = runtime()?;
    let (address, id) = (signed.address.clone(), signed.id.clone());
    said(&tr!("Working for {}. Press ctrl+c to stop.", address));
    Worker {
        address,
        id,
        name: named(),
        runtime,
        access: Arc::new(signed.kept_in(home)),
        noted: news,
    }
    .work()
}

fn fresh(home: &Path) -> Result<String, String> {
    if let Some(known) = Signed::read(home) {
        return Ok(known.id);
    }
    let key = files::fresh_key()?;
    Ok(key.get(..ID).unwrap_or(&key).to_string())
}

pub fn run(asked: Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let home = Path::new(&home);
    local::private_folder(home)?;
    match asked {
        Asked::Connect(address, key) => {
            runtime()?;
            let id = fresh(home)?;
            let signed = match key {
                Some(key) => Signed::keyed(&address, &id, key.trim()),
                None => signed::browsed(&address, &id)?,
            };
            signed.keep(home)?;
            works(home, signed)
        }
        Asked::Resume => match Signed::read(home) {
            Some(signed) => works(home, signed),
            None => Err(help()),
        },
        Asked::Disconnect => {
            if let Some(signed) = Signed::read(home) {
                signed.revoke();
            }
            signed::forget(home)?;
            said(tr!("This machine is no longer a worker."));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;

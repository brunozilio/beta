use super::phone::{self, Started};
use super::startup::{home, interactive, loaded, open};
use crate::client::Ran;
use crate::trail::by_hand;
use remote::process::DAEMON;
use std::env;
use std::path::Path;
use words::tr;

const VERBS: [&str; 14] = [
    "git", "mail", "workflow", "plugins", "access", "cloud", "on", "update", "web", "server",
    "daemon", "sign-in", "voice", "model",
];

fn named(args: &[String]) -> Option<String> {
    let asks = |word: &String| [crate::service::BUSY, crate::service::UPDATE].contains(&&**word);
    if args.first().is_some_and(|first| first == DAEMON) && args.get(1).is_some_and(asks) {
        return None;
    }
    let first = args.first().filter(|each| VERBS.contains(&each.as_str()))?;
    let second = args.get(1).filter(|each| toolbox::line::plain(each));
    Some(match second {
        Some(second) => format!("{first} {second}"),
        None => first.clone(),
    })
}

pub fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (named, home) = (named(&args), home()?);
    let note = |did: &str| {
        if let Some(command) = &named {
            by_hand(Path::new(&home), did, &[("command", command)]);
        }
    };
    note("run");
    chosen(&args).inspect_err(|_| note("run failed"))
}

type Done = Result<(), String>;

fn printed(args: &[String]) -> Result<Option<Done>, String> {
    if let Some(wanted) = crate::print::accounts::asked(args)? {
        let loaded = super::plugins::added(Vec::new(), &home()?);
        return Ok(Some(crate::print::accounts::run(loaded, &wanted)));
    }
    if let Some(asked) = crate::print::title::asked(args)? {
        let loaded = super::plugins::added(Vec::new(), &home()?);
        return Ok(Some(crate::print::title::run(loaded, &asked)));
    }
    if let Some(asked) = crate::print::probe::asked(args)? {
        let loaded = super::plugins::added(Vec::new(), &home()?);
        return Ok(Some(crate::print::probe::run(loaded, &asked)));
    }
    Ok(None)
}

fn chosen(args: &[String]) -> Result<(), String> {
    if let Some(wanted) = crate::git::asked(args)? {
        return crate::git::run(&wanted);
    }
    if let Some(asked) = crate::mail::asked(args)? {
        return crate::mail::run(&asked);
    }
    if let Some(asked) = crate::voice::asked(args)? {
        return crate::voice::run(&asked);
    }
    if let Some(asked) = crate::mind::asked(args)? {
        return crate::mind::run(&asked);
    }
    if let Some(asked) = crate::flows::asked(args)? {
        return crate::flows::run(&asked);
    }
    if let Some(asked) = crate::installing::asked(args)? {
        return crate::installing::run(&asked);
    }
    if let Some(asked) = crate::access::asked(args)? {
        return crate::access::run(&asked);
    }
    if let Some(words) = crate::cloud::asked(args)? {
        return crate::cloud::run(&words);
    }
    if let Some(asked) = crate::client::asked::asked(args)? {
        if asked != crate::client::asked::Asked::Disconnect && !interactive() {
            return Err(tr!("this needs a terminal; run it in one").to_string());
        }
        return crate::client::asked::run(&home()?, asked);
    }
    if crate::updating::asked(args)? {
        return crate::updating::run();
    }
    if let Some(asked) = crate::served::asked(args)? {
        return crate::served::run(asked);
    }
    if let Some(asked) = crate::service::asked(args)? {
        return crate::service::run(&asked);
    }
    if let Some(done) = printed(args)? {
        return done;
    }
    if let Some(provider) = crate::signin::asked(args)? {
        return crate::signin::run(&provider);
    }
    if let Some(asked) = crate::print::asked(args)? {
        return crate::print::run(super::plugins::added(Vec::new(), &home()?), &asked);
    }
    match phone::started() {
        Started::Daemon => phone::daemon(&home()?, false),
        Started::Terminal if interactive() => match crate::client::run(&home()?)? {
            Ran::Done => Ok(()),
            Ran::Alone(problems) => open(loaded(problems)?, Started::Terminal),
        },
        started => open(loaded(Vec::new())?, started),
    }
}

#[cfg(test)]
mod tests;

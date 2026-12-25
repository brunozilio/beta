use super::startup::home;
use crate::trail::by_hand;
use remote::process::DAEMON;
use std::env;
use std::io::Write;
use std::path::Path;
use words::tr;

const VERBS: [&str; 11] = [
    "mail", "workflow", "plugins", "access", "cloud", "update", "web", "server", "daemon",
    "sign-in", "worker",
];
const VERSION: [&str; 2] = ["--version", "-V"];
const HELP: [&str; 3] = ["--help", "-h", "help"];

fn help() -> String {
    tr!(
        "{0} runs on a server and is used in the browser.\n\n{0} server runs it here, and {0} web opens its page.\n{0} cloud install sets up a server step by step; {0} cloud --help says what looks after it.\n{0} worker connect <address> makes this machine a worker of a server.\n{0} access list shows who may enter; {0} access password <name> changes a password.\n{0} daemon status shows what runs in the background.\n{0} plugins, {0} workflow, {0} mail and {0} sign-in are for scripts.\n{0} -p <prompt> answers once and leaves.\n{0} update brings this program to the latest version, and {0} --version names it.",
        sys::brand::name()
    )
}

fn named(args: &[String]) -> Option<String> {
    let asks = |word: &String| {
        [
            crate::service::BUSY,
            crate::service::CHECK,
            crate::service::UPDATE,
        ]
        .contains(&&**word)
    };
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
    if let Some(asked) = crate::mail::asked(args)? {
        return crate::mail::run(&asked);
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
    if crate::updating::asked(args)? {
        return crate::updating::run();
    }
    if let Some(asked) = crate::served::asked(args)? {
        return crate::served::run(asked);
    }
    if let Some(asked) = crate::service::asked(args)? {
        return crate::service::run(&asked);
    }
    if let Some(asked) = crate::crew::asked(args)? {
        return crate::crew::run(asked);
    }
    if crate::station::asked(args) {
        return crate::station::serve();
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
    let said = match args {
        [] => help(),
        [word] if HELP.contains(&word.as_str()) => help(),
        [word] if VERSION.contains(&word.as_str()) => {
            format!("{} {}", sys::brand::name(), env!("CARGO_PKG_VERSION"))
        }
        [word, ..] => return Err(tr!("{} is not a command.\n\n{}", word, help())),
    };
    let _ = writeln!(std::io::stdout(), "{said}");
    Ok(())
}

#[cfg(test)]
mod tests;

use super::phone::{self, Started};
use super::startup::{home, interactive, loaded, open};
use crate::client::Ran;
use std::env;
use words::tr;

pub fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Some(wanted) = crate::git::asked(&args)? {
        return crate::git::run(&wanted);
    }
    if let Some(asked) = crate::mail::asked(&args)? {
        return crate::mail::run(&asked);
    }
    if let Some(asked) = crate::flows::asked(&args)? {
        return crate::flows::run(&asked);
    }
    if let Some(asked) = crate::installing::asked(&args)? {
        return crate::installing::run(&asked);
    }
    if let Some(asked) = crate::access::asked(&args)? {
        return crate::access::run(&asked);
    }
    if let Some(verb) = crate::cloud::asked(&args)? {
        return crate::cloud::run(&verb);
    }
    if let Some(asked) = crate::client::far::asked(&args)? {
        if !interactive() {
            return Err(tr!("this needs a terminal; run it in one").to_string());
        }
        return crate::client::far::run(&home()?, asked);
    }
    if crate::updating::asked(&args)? {
        return crate::updating::run();
    }
    if let Some(asked) = crate::served::asked(&args)? {
        return crate::served::run(asked);
    }
    if let Some(asked) = crate::service::asked(&args)? {
        return crate::service::run(&asked);
    }
    if let Some(provider) = crate::signin::asked(&args)? {
        return crate::signin::run(&provider);
    }
    if let Some(asked) = crate::print::asked(&args)? {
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

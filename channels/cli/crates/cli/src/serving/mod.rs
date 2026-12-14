use serve::{Machine, Named};
use std::sync::Arc;
use sys::tr;

const SERVE: &str = "serve";
const STDIO: &str = "--stdio";

pub fn asked(args: &[String]) -> Result<bool, String> {
    match args {
        [first, second] if first == SERVE && second == STDIO => Ok(true),
        [first, ..] if first == SERVE => Err(tr!(
            "{0} serve speaks the session protocol over its standard input and output; run {0} serve --stdio",
            sys::brand::name()
        )),
        _ => Ok(false),
    }
}

pub fn machine(home: String) -> Machine {
    Machine {
        http: Arc::new(local::http::Http),
        clock: Arc::new(local::clock::Clock),
        random: Arc::new(local::random::Random),
        platform: crate::app::startup::platform(),
        engine: Named {
            name: sys::brand::name().to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            build: remote::process::build().to_string(),
        },
        home,
    }
}

pub fn run() -> Result<(), String> {
    let machine = machine(crate::app::startup::home()?);
    serve::serve(
        machine,
        Box::new(std::io::stdin()),
        Box::new(std::io::stdout()),
    );
    Ok(())
}

#[cfg(test)]
mod tests;

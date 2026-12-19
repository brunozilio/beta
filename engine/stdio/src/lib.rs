mod assembled;

use std::io::Write;

const STDIO: &str = "--stdio";
const RUNS: &str = "--runs";
const VERSION: &str = "--version";

#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    Sessions,
    Runs,
    Version,
}

pub fn program() -> String {
    format!("{}-engine", sys::brand::name())
}

pub fn asked(args: &[String]) -> Result<Asked, String> {
    let rest: Vec<&str> = args.iter().map(String::as_str).collect();
    let rest: Vec<&str> = rest.into_iter().filter(|arg| *arg != STDIO).collect();
    let twice = args.iter().filter(|arg| *arg == STDIO).count() > 1;
    match rest.as_slice() {
        [] if !twice => Ok(Asked::Sessions),
        [only] if !twice && *only == RUNS => Ok(Asked::Runs),
        [only] if *only == VERSION && rest.len() == args.len() => Ok(Asked::Version),
        _ => Err(format!(
            "{0} speaks over its standard input and output: run {0} or {0} --stdio for the session protocol (agents), {0} --runs for the run protocol (workflows), or {0} --version",
            program()
        )),
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    match asked(args)? {
        Asked::Version => {
            let said = writeln!(
                std::io::stdout(),
                "{} {}",
                program(),
                env!("CARGO_PKG_VERSION")
            );
            said.map_err(|error| format!("could not write the version: {error}"))
        }
        Asked::Sessions => {
            let machine = assembled::machine()?;
            serve::serve(
                machine,
                Box::new(std::io::stdin()),
                Box::new(std::io::stdout()),
            );
            Ok(())
        }
        Asked::Runs => {
            let machine = assembled::machine()?;
            serve::workflow::serve(
                machine,
                Box::new(std::io::stdin()),
                Box::new(std::io::stdout()),
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;

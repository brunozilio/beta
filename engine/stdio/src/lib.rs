mod assembled;

use std::io::Write;

const STDIO: &str = "--stdio";
const VERSION: &str = "--version";

#[derive(Debug, PartialEq, Eq)]
pub enum Asked {
    Serve,
    Version,
}

pub fn program() -> String {
    format!("{}-engine", sys::brand::name())
}

pub fn asked(args: &[String]) -> Result<Asked, String> {
    match args {
        [] => Ok(Asked::Serve),
        [only] if only == STDIO => Ok(Asked::Serve),
        [only] if only == VERSION => Ok(Asked::Version),
        _ => Err(format!(
            "{0} speaks the session protocol over its standard input and output; run {0} or {0} --stdio, or {0} --version",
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
        Asked::Serve => {
            let machine = assembled::machine()?;
            serve::serve(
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

mod app;
mod browsing;
mod catalog;
mod commands;
mod connectors;
mod jobs;
#[cfg(test)]
mod mock;
mod panel;
mod providers;
mod screen;
mod signin;
mod status;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    match app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "error: {message}");
            ExitCode::FAILURE
        }
    }
}

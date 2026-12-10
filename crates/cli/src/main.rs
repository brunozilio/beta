use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    match cli::app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "error: {message}");
            ExitCode::FAILURE
        }
    }
}

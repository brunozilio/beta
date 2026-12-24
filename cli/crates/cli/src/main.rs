use std::io::Write;
use std::process::ExitCode;
use words::tr;

fn main() -> ExitCode {
    if let Some(code) = cli::crew::carried() {
        return ExitCode::from(code);
    }
    match cli::app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let told = words::translate(&message);
            let _ = writeln!(std::io::stderr(), "{}", tr!("error: {}", told));
            ExitCode::FAILURE
        }
    }
}

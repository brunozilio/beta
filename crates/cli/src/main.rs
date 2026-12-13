use std::io::Write;
use std::process::ExitCode;
use sys::tr;

fn main() -> ExitCode {
    match cli::app::run(builtin::ai_providers::registry::registry()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(
                std::io::stderr(),
                "{}",
                tr!("error: {}", sys::words::translate(&message))
            );
            ExitCode::FAILURE
        }
    }
}

use std::io::Write;
use std::process::ExitCode;
use words::tr;

fn main() -> ExitCode {
    ui::guard::install();
    match cli::app::run(builtin::ai_providers::registry::registry()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(
                std::io::stderr(),
                "{}",
                tr!("error: {}", words::translate(&message))
            );
            ExitCode::FAILURE
        }
    }
}

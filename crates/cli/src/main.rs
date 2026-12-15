use std::io::Write;
use std::process::ExitCode;
use words::tr;

fn main() -> ExitCode {
    ui::guard::install();
    match cli::app::run() {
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

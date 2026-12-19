use std::io::Write;
use std::process::ExitCode;
use words::tr;

fn main() -> ExitCode {
    ui::guard::install();
    match cli::app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let told = words::translate(&message);
            let shown = match cli::app::started_by_the_daemon() {
                true => told,
                false => tr!("error: {}", told),
            };
            let _ = writeln!(std::io::stderr(), "{shown}");
            ExitCode::FAILURE
        }
    }
}

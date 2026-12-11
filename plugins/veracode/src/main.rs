use std::process::ExitCode;

fn main() -> ExitCode {
    plugin::guest::run(veracode::offer())
}

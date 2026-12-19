use std::process::ExitCode;

fn main() -> ExitCode {
    plugin::guest::run(development_workflow::offer())
}

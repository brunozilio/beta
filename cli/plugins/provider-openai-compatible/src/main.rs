use std::process::ExitCode;

fn main() -> ExitCode {
    plugin::guest::run(Ok(provider_openai_compatible::offer()))
}

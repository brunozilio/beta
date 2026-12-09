use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};

const DEFAULT_SECONDS: usize = 120;
const MAX_SECONDS: usize = 600;
const MAX_CHARS: usize = 30_000;

pub struct Bash;

impl Tool for Bash {
    fn name(&self) -> &'static str {
        "bash"
    }

    fn description(&self) -> &'static str {
        "Run a shell command in the project root and return its output. A non-zero exit is an error."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("command", Schema::String, "Shell command to run"),
            optional(
                "timeout",
                Schema::Integer,
                "Seconds to wait (default 120, maximum 600)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let seconds = args::count(input, "timeout")?
            .unwrap_or(DEFAULT_SECONDS)
            .clamp(1, MAX_SECONDS);
        let output = ctx.shell.run(command, ctx.root, seconds as u64 * 1000)?;
        let text = clip(&output.text);
        if output.status == 0 {
            return Ok(if text.is_empty() {
                "(no output)".into()
            } else {
                text
            });
        }
        Err(format!("exit status {}:\n{text}", output.status))
    }
}

fn clip(text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(MAX_CHARS).collect();
    format!("{kept}\n... output cut at {MAX_CHARS} characters; filter it with grep or head")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::testing::{Rig, args};
    use sdk::ports::Output;

    fn says(status: i32, text: &str) -> Result<Output, String> {
        Ok(Output {
            status,
            text: text.into(),
        })
    }

    #[test]
    fn runs_in_the_root_with_the_default_timeout() {
        let rig = Rig::new().shell_says(says(0, "hi\n"));
        let out = Bash
            .run(&rig.ctx(), &args(r#"{"command":"echo hi"}"#))
            .unwrap();
        assert_eq!(out, "hi\n");
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(calls[0], ("echo hi".into(), "/work".into(), 120_000));
    }

    #[test]
    fn the_timeout_is_converted_and_capped() {
        let rig = Rig::new().shell_says(says(0, "")).shell_says(says(0, ""));
        Bash.run(&rig.ctx(), &args(r#"{"command":"a","timeout":5}"#))
            .unwrap();
        Bash.run(&rig.ctx(), &args(r#"{"command":"a","timeout":99999}"#))
            .unwrap();
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(calls[0].2, 5_000);
        assert_eq!(calls[1].2, 600_000);
    }

    #[test]
    fn silent_success_says_so() {
        let rig = Rig::new().shell_says(says(0, ""));
        let out = Bash
            .run(&rig.ctx(), &args(r#"{"command":"true"}"#))
            .unwrap();
        assert_eq!(out, "(no output)");
    }

    #[test]
    fn a_non_zero_exit_is_an_error_with_status_and_output() {
        let rig = Rig::new().shell_says(says(2, "boom"));
        let err = Bash
            .run(&rig.ctx(), &args(r#"{"command":"make"}"#))
            .unwrap_err();
        assert_eq!(err, "exit status 2:\nboom");
    }

    #[test]
    fn a_shell_failure_passes_through() {
        let rig = Rig::new().shell_says(Err("timed out after 5s".into()));
        let err = Bash
            .run(&rig.ctx(), &args(r#"{"command":"sleep 9"}"#))
            .unwrap_err();
        assert_eq!(err, "timed out after 5s");
    }

    #[test]
    fn long_output_is_cut_with_a_note() {
        let rig = Rig::new().shell_says(says(0, &"x".repeat(40_000)));
        let out = Bash
            .run(&rig.ctx(), &args(r#"{"command":"cat big"}"#))
            .unwrap();
        assert!(out.contains("output cut at 30000"));
    }

    #[test]
    fn an_empty_command_says_what_to_pass() {
        let rig = Rig::new();
        let err = Bash
            .run(&rig.ctx(), &args(r#"{"command":" "}"#))
            .unwrap_err();
        assert!(err.contains("non-empty"));
        assert!(rig.shell.calls.lock().unwrap().is_empty());
    }
}

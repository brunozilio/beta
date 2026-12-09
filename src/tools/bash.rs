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
        "Run a shell command and return its output. It runs in the project root, or in `folder` when given. A non-zero exit is an error."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("command", Schema::String, "Shell command to run"),
            optional(
                "folder",
                Schema::String,
                "Folder to run in, relative to the project root (default: the root)",
            ),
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

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        let folder = input.get("folder").and_then(Value::as_str);
        folder.map(str::to_string).into_iter().collect()
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let seconds = args::count(input, "timeout")?
            .unwrap_or(DEFAULT_SECONDS)
            .clamp(1, MAX_SECONDS);
        let folder = match input.get("folder").and_then(Value::as_str) {
            None => ctx.root.to_string(),
            Some(folder) if folder.starts_with('/') => folder.to_string(),
            Some(folder) => format!("{}/{folder}", ctx.root),
        };
        let output = ctx.shell.run(command, &folder, seconds as u64 * 1000)?;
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
    fn a_folder_is_where_the_command_runs_and_a_path_the_guardrails_see() {
        let rig = Rig::new().shell_says(says(0, "")).shell_says(says(0, ""));
        let inside = args(r#"{"command":"make","folder":".beta/worktrees/ABC-1"}"#);
        Bash.run(&rig.ctx(), &inside).unwrap();
        Bash.run(
            &rig.ctx(),
            &args(r#"{"command":"ls","folder":"/work/pay"}"#),
        )
        .unwrap();
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(calls[0].1, "/work/.beta/worktrees/ABC-1");
        assert_eq!(calls[1].1, "/work/pay");
        assert_eq!(Bash.paths(&inside), vec![".beta/worktrees/ABC-1"]);
        assert!(Bash.paths(&args(r#"{"command":"ls"}"#)).is_empty());
        assert!(!Bash.edits());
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

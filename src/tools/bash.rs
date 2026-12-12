use super::args;
use super::reading::reads_only;
use json::Value;
use json::schema::{Field, Schema, optional, required};
use sdk::{Output, Tool, ToolCtx};

const DEFAULT_SECONDS: usize = 120;
const MAX_SECONDS: usize = 600;
const MAX_CHARS: usize = 8_000;
const WHOLE_CHARS: usize = 16_000_000;
const CUT_HINT: &str = "to see the rest, run it again filtered with grep, head or tail, or send the output to a file and grep it";

pub struct Bash;

impl Tool for Bash {
    fn name(&self) -> &'static str {
        "bash"
    }

    fn description(&self) -> &'static str {
        "Run a shell command, wait for it to end and return its output. It runs in the project root, or in `folder` when given. A non-zero exit is an error. A server or watcher never ends: start it with bash_background. A file that is your work (code, configuration, a text the person asked for) is never created or changed with it (`>`, `>>`, `tee`, a heredoc, `sed -i`): write_file creates or replaces one and edit_file changes one, so the person sees the lines added and removed. Sending a command's own output to a log or a temporary file with `>` is fine."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("command", Schema::String, "Shell command to run"),
            folder_field(),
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

    fn read_only_for(&self, input: &Value) -> bool {
        input
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(reads_only)
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        ran(ctx, input, &|text| shown(ctx, text))
    }

    fn run_whole(&self, ctx: &ToolCtx, input: &Value) -> Result<Output, String> {
        let whole = |text: &str| sdk::cut(text, WHOLE_CHARS, CUT_HINT);
        ran(ctx, input, &whole).map(Output::from)
    }
}

fn ran(ctx: &ToolCtx, input: &Value, shown: &dyn Fn(&str) -> String) -> Result<String, String> {
    let command = args::filled(input, "command")?;
    let seconds = args::count(input, "timeout")?
        .unwrap_or(DEFAULT_SECONDS)
        .clamp(1, MAX_SECONDS);
    let command = super::coauthor::signed(command);
    let output = ctx
        .shell
        .run(&command, &folder(ctx, input), seconds as u64 * 1000)
        .map_err(|error| shown(&error))?;
    let text = shown(&output.text);
    if output.status == 0 {
        return Ok(if text.is_empty() {
            "(no output)".into()
        } else {
            text
        });
    }
    Err(format!("exit status {}:\n{text}", output.status))
}

pub fn folder(ctx: &ToolCtx, input: &Value) -> String {
    let folder = input.get("folder").and_then(Value::as_str);
    args::resolve(ctx.root, folder.unwrap_or_default())
}

pub fn folder_field() -> Field {
    optional(
        "folder",
        Schema::String,
        "Folder to run in, relative to the project root (default: the root)",
    )
}

fn shown(ctx: &ToolCtx, text: &str) -> String {
    if text.chars().count() <= MAX_CHARS {
        return text.to_string();
    }
    match ctx.shell.keep(text) {
        Some(path) => sdk::cut(
            text,
            MAX_CHARS,
            &format!(
                "the whole output is saved in {path}: grep it or read the part you need instead of running the command again"
            ),
        ),
        None => clip(text),
    }
}

pub fn clip(text: &str) -> String {
    sdk::cut(text, MAX_CHARS, CUT_HINT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::ports::Output;
    use testkit::{Rig, args};

    #[test]
    fn the_description_points_file_changes_to_the_file_tools() {
        let text = Bash.description();
        assert!(text.contains("is never created or changed with it"));
        assert!(text.contains("a command's own output to a log"));
        assert!(text.contains("write_file") && text.contains("edit_file"));
    }

    fn says(status: i32, text: &str) -> Result<Output, String> {
        Ok(Output {
            status,
            text: text.into(),
        })
    }

    #[test]
    fn a_script_gets_the_whole_output_the_model_gets_cut() {
        let long = "line\n".repeat(5_000);
        let rig = Rig::new()
            .shell_says(says(0, &long))
            .shell_says(says(0, &long))
            .shell_says(says(2, "no"));
        let input = args(r#"{"command":"cat big"}"#);
        let whole = Bash.run_whole(&rig.ctx(), &input).unwrap().text;
        assert_eq!(whole, long);
        assert!(Bash.run(&rig.ctx(), &input).unwrap().len() < long.len());
        let failed = Bash.run_whole(&rig.ctx(), &input).unwrap_err();
        assert_eq!(failed, "exit status 2:\nno");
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
        let inside = args(&sys::brand::fill(
            r#"{"command":"make","folder":"{folder}/worktrees/ABC-1"}"#,
        ));
        Bash.run(&rig.ctx(), &inside).unwrap();
        Bash.run(
            &rig.ctx(),
            &args(r#"{"command":"ls","folder":"/work/pay"}"#),
        )
        .unwrap();
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(
            calls[0].1,
            sys::brand::fill("/work/{folder}/worktrees/ABC-1")
        );
        assert_eq!(calls[1].1, "/work/pay");
        assert_eq!(
            Bash.paths(&inside),
            vec![sys::brand::fill("{folder}/worktrees/ABC-1")]
        );
        assert!(Bash.paths(&args(r#"{"command":"ls"}"#)).is_empty());
        assert!(!Bash.edits());
    }

    #[test]
    fn a_commit_runs_with_the_agent_as_its_coauthor() {
        let rig = Rig::new().shell_says(says(0, ""));
        Bash.run(&rig.ctx(), &args(r#"{"command":"git commit -m x"}"#))
            .unwrap();
        let calls = rig.shell.calls.lock().unwrap();
        let trailer = sys::brand::trailer();
        assert_eq!(calls[0].0, format!("git commit --trailer '{trailer}' -m x"));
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
    fn long_output_keeps_its_end_and_says_how_to_see_the_rest() {
        let long = format!("{}FAILED: 1 test\n", "ok\n".repeat(20_000));
        let rig = Rig::new().shell_says(says(1, &long));
        let err = Bash
            .run(&rig.ctx(), &args(r#"{"command":"make test"}"#))
            .unwrap_err();
        assert!(err.contains("left out here"));
        assert!(err.contains("FAILED: 1 test\n... only the first and last lines were kept"));
        assert!(err.contains("the whole output is saved in /tmp/output-1.log"));
        assert_eq!(rig.shell.kept.lock().unwrap()[0], long);
    }

    #[test]
    fn short_output_is_not_saved_and_a_long_timeout_is_cut_too() {
        let rig = Rig::new()
            .shell_says(says(0, "short\n"))
            .shell_says(Err(format!(
                "timed out; it printed this before:\n{}",
                "x\n".repeat(40_000)
            )));
        Bash.run(&rig.ctx(), &args(r#"{"command":"echo"}"#))
            .unwrap();
        assert!(rig.shell.kept.lock().unwrap().is_empty());
        let err = Bash
            .run(&rig.ctx(), &args(r#"{"command":"slow"}"#))
            .unwrap_err();
        assert!(err.starts_with("timed out; it printed this before:"));
        assert!(err.contains("left out here") && err.contains("/tmp/output-1.log"));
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

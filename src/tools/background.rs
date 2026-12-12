use super::args;
use super::bash::{clip, folder, folder_field};
use json::Value;
use json::schema::{Schema, required};
use sdk::ports::Progress;
use sdk::{Tool, ToolCtx};

pub struct BashBackground;

pub struct BashOutput;

pub struct BashKill;

fn id_schema() -> Schema {
    Schema::Object(vec![required(
        "id",
        Schema::String,
        "Id returned by bash_background",
    )])
}

pub fn state(exit: Option<i32>) -> String {
    match exit {
        None => "running".to_string(),
        Some(status) if status < 0 => "stopped".to_string(),
        Some(status) => format!("exited with status {status}"),
    }
}

fn report(progress: &Progress) -> String {
    let text = if progress.text.is_empty() {
        "(no new output)".to_string()
    } else {
        clip(&progress.text)
    };
    format!("{}\n{text}", state(progress.exit))
}

impl Tool for BashBackground {
    fn name(&self) -> &'static str {
        "bash_background"
    }

    fn description(&self) -> &'static str {
        "Start a command that keeps running (a server, a watcher, a slow build) without waiting for it. It runs in the project root, or in `folder` when given. Returns an id: read its output with bash_output and stop it with bash_kill when done."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("command", Schema::String, "Shell command to start"),
            folder_field(),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths(&self, input: &Value) -> Vec<String> {
        args::raw_path(input, "folder")
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let mark = super::coauthor::mark();
        let id = ctx
            .shell
            .start_with(command, &folder(ctx, input), &[(&mark, "1")])?;
        Ok(format!(
            "Started {id}. Read its output with bash_output and stop it with bash_kill."
        ))
    }
}

impl Tool for BashOutput {
    fn name(&self) -> &'static str {
        "bash_output"
    }

    fn description(&self) -> &'static str {
        "Read what a background command printed since the last read, and whether it is still running."
    }

    fn schema(&self) -> Schema {
        id_schema()
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        Ok(report(&ctx.shell.read(args::filled(input, "id")?)?))
    }
}

impl Tool for BashKill {
    fn name(&self) -> &'static str {
        "bash_kill"
    }

    fn description(&self) -> &'static str {
        "Stop a background command and everything it started. Returns its remaining output."
    }

    fn schema(&self) -> Schema {
        id_schema()
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        Ok(report(&ctx.shell.stop(args::filled(input, "id")?)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use testkit::{Rig, args};

    fn progress(text: &str, exit: Option<i32>) -> Result<Progress, String> {
        Ok(Progress {
            text: text.into(),
            exit,
        })
    }

    #[test]
    fn a_background_command_starts_in_its_folder_and_returns_the_id() {
        let rig = Rig::new();
        let input = args(&sys::brand::fill(
            r#"{"command":"npm start","folder":"{folder}/worktrees/ABC-1"}"#,
        ));
        let out = BashBackground.run(&rig.ctx(), &input).unwrap();
        assert!(out.starts_with("Started bg_1."));
        let marked = rig.shell.marked.lock().unwrap();
        assert_eq!(
            marked[0],
            vec![format!("{}=1", super::super::coauthor::mark())]
        );
        let started = rig.shell.started.lock().unwrap();
        assert_eq!(
            started[0],
            (
                "npm start".into(),
                sys::brand::fill("/work/{folder}/worktrees/ABC-1")
            )
        );
        assert_eq!(
            BashBackground.paths(&input),
            vec![sys::brand::fill("{folder}/worktrees/ABC-1")]
        );
        assert!(!BashBackground.read_only() && !BashBackground.edits());
    }

    #[test]
    fn the_output_says_whether_the_command_still_runs() {
        let rig = Rig::new();
        rig.shell.progresses(progress("listening on 3000\n", None));
        rig.shell.progresses(progress("", Some(2)));
        let input = args(r#"{"id":"bg_1"}"#);
        let first = BashOutput.run(&rig.ctx(), &input).unwrap();
        assert_eq!(first, "running\nlistening on 3000\n");
        let second = BashOutput.run(&rig.ctx(), &input).unwrap();
        assert_eq!(second, "exited with status 2\n(no new output)");
        assert!(BashOutput.read_only());
        assert_eq!(rig.shell.asked.lock().unwrap()[0], ("bg_1".into(), false));
    }

    #[test]
    fn kill_stops_the_command_and_returns_what_was_left() {
        let rig = Rig::new();
        rig.shell.progresses(progress("bye\n", Some(-1)));
        let out = BashKill.run(&rig.ctx(), &args(r#"{"id":"bg_1"}"#)).unwrap();
        assert_eq!(out, "stopped\nbye\n");
        assert_eq!(rig.shell.asked.lock().unwrap()[0], ("bg_1".into(), true));
        assert!(!BashKill.read_only());
    }

    #[test]
    fn an_unknown_id_or_an_empty_command_says_what_to_pass() {
        let rig = Rig::new();
        rig.shell
            .progresses(Err("no background command has the id bg_9".into()));
        let unknown = BashOutput.run(&rig.ctx(), &args(r#"{"id":"bg_9"}"#));
        assert!(unknown.unwrap_err().contains("bg_9"));
        let empty = BashBackground.run(&rig.ctx(), &args(r#"{"command":" "}"#));
        assert!(empty.unwrap_err().contains("non-empty"));
        assert!(rig.shell.started.lock().unwrap().is_empty());
    }
}

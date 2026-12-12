mod place;

use super::args;
use super::reading::reads_only;
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Output, Tool, ToolCtx};
use std::sync::{Mutex, PoisonError};

const DEFAULT_MS: usize = 120_000;
const MAX_MS: usize = 600_000;
const MAX_CHARS: usize = 8_000;
const WHOLE_CHARS: usize = 16_000_000;
const CUT_HINT: &str = "to see the rest, run it again filtered with grep, head or tail, or send the output to a file and grep it";

#[derive(Default)]
pub struct Bash {
    folders: Mutex<Vec<(String, String)>>,
}

impl Tool for Bash {
    fn name(&self) -> &'static str {
        "Bash"
    }

    fn description(&self) -> &'static str {
        "Run a shell command and return its output. The working folder persists between commands: a `cd` moves the next ones too; the first command starts in the project root. A non-zero exit is an error. A server, a watcher or a slow build goes in the background with run_in_background: true, which returns a task id at once; read its output with TaskOutput and stop it with TaskStop. A file that is your work (code, configuration, a text the person asked for) is never created or changed with it (`>`, `>>`, `tee`, a heredoc, `sed -i`): Write creates or replaces one and Edit changes one, so the person sees the lines added and removed. Sending a command's own output to a log or a temporary file with `>` is fine."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("command", Schema::String, "The command to execute"),
            optional(
                "description",
                Schema::String,
                "Clear, concise description of what this command does in active voice, in 5 to 10 words",
            ),
            optional(
                "timeout",
                Schema::Integer,
                "Optional timeout in milliseconds (default 120000, maximum 600000)",
            ),
            optional(
                "run_in_background",
                Schema::Boolean,
                "Set to true to run this command in the background; read its output later with TaskOutput",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn read_only_for(&self, input: &Value) -> bool {
        !args::flag(input, "run_in_background")
            && input
                .get("command")
                .and_then(Value::as_str)
                .is_some_and(reads_only)
    }

    fn edits(&self) -> bool {
        false
    }

    fn paths_in(&self, ctx: &ToolCtx, input: &Value) -> Vec<String> {
        let current = self.held(ctx.agent);
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        match (current, place::target(command)) {
            (Some(current), _) => vec![place::entered(&current, command)],
            (None, Some(target)) => vec![target.to_string()],
            (None, None) => Vec::new(),
        }
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        self.ran(ctx, input, &|text| shown(ctx, text))
    }

    fn run_whole(&self, ctx: &ToolCtx, input: &Value) -> Result<Output, String> {
        let whole = |text: &str| sdk::cut(text, WHOLE_CHARS, CUT_HINT);
        self.ran(ctx, input, &whole).map(Output::from)
    }
}

impl Bash {
    fn held(&self, agent: &str) -> Option<String> {
        let folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        let found = folders.iter().find(|(owner, _)| owner == agent);
        found.map(|(_, folder)| folder.clone())
    }

    fn keep(&self, agent: &str, folder: String) {
        let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        folders.retain(|(owner, _)| owner != agent);
        folders.push((agent.to_string(), folder));
    }

    fn folder(&self, ctx: &ToolCtx) -> String {
        let kept = self
            .held(ctx.agent)
            .filter(|folder| ctx.files.list(folder).is_ok());
        kept.unwrap_or_else(|| ctx.root.to_string())
    }

    fn ran(
        &self,
        ctx: &ToolCtx,
        input: &Value,
        shown: &dyn Fn(&str) -> String,
    ) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let mark = super::coauthor::mark();
        let folder = self.folder(ctx);
        if args::flag(input, "run_in_background") {
            let id = ctx.shell.start_with(command, &folder, &[(&mark, "1")])?;
            return Ok(format!(
                "Started {id} in the background. Read its output with TaskOutput and stop it with TaskStop."
            ));
        }
        let ms = args::count(input, "timeout")?
            .unwrap_or(DEFAULT_MS)
            .clamp(1_000, MAX_MS);
        let output = ctx
            .shell
            .run_with(
                &place::wrapped(command),
                &folder,
                ms as u64,
                &[(&mark, "1")],
            )
            .map_err(|error| shown(&error))?;
        let (printed, ended) = place::split(&output.text);
        if let Some(ended) = ended {
            self.keep(ctx.agent, ended);
        }
        let text = shown(&printed);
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

pub fn moved_to(command: &str) -> Option<&str> {
    place::target(command)
}

pub fn clip(text: &str) -> String {
    sdk::cut(text, MAX_CHARS, CUT_HINT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::ports::Output as Ran;
    use testkit::{Rig, args};

    fn says(status: i32, text: &str) -> Result<Ran, String> {
        Ok(Ran {
            status,
            text: text.into(),
        })
    }

    fn ended(text: &str, folder: &str) -> Result<Ran, String> {
        says(0, &format!("{text}\n\u{1e}cwd={folder}\n"))
    }

    #[test]
    fn the_description_points_file_changes_to_the_file_tools() {
        let text = Bash::default().description();
        assert!(text.contains("is never created or changed with it"));
        assert!(text.contains("a command's own output to a log"));
        assert!(text.contains("Write") && text.contains("Edit"));
        assert!(text.contains("run_in_background"));
    }

    #[test]
    fn a_script_gets_the_whole_output_the_model_gets_cut() {
        let long = "line\n".repeat(5_000);
        let rig = Rig::new()
            .shell_says(says(0, &long))
            .shell_says(says(0, &long))
            .shell_says(says(2, "no"));
        let input = args(r#"{"command":"cat big"}"#);
        let bash = Bash::default();
        let whole = bash.run_whole(&rig.ctx(), &input).unwrap().text;
        assert_eq!(whole, long);
        assert!(bash.run(&rig.ctx(), &input).unwrap().len() < long.len());
        let failed = bash.run_whole(&rig.ctx(), &input).unwrap_err();
        assert_eq!(failed, "exit status 2:\nno");
    }

    #[test]
    fn runs_in_the_root_with_the_default_timeout_and_the_co_author_mark() {
        let rig = Rig::new().shell_says(says(0, "hi\n"));
        let out = Bash::default()
            .run(
                &rig.ctx(),
                &args(r#"{"command":"echo hi","description":"Say hi"}"#),
            )
            .unwrap();
        assert_eq!(out, "hi\n");
        let calls = rig.shell.calls.lock().unwrap();
        assert!(calls[0].0.starts_with("echo hi\n__status=$?"));
        assert_eq!((calls[0].1.as_str(), calls[0].2), ("/work", 120_000));
        let marked = rig.shell.marked.lock().unwrap();
        assert_eq!(
            marked[0],
            vec![format!("{}=1", super::super::coauthor::mark())]
        );
    }

    #[test]
    fn the_folder_a_command_moves_to_is_where_the_next_one_runs() {
        let worktree = sys::brand::fill("/work/{folder}/worktrees/ABC-1");
        let rig = Rig::new()
            .with_file(&format!("{worktree}/README.md"), "x")
            .shell_says(ended("", &worktree))
            .shell_says(ended("built", &worktree));
        let bash = Bash::default();
        let into = args(&sys::brand::fill(
            r#"{"command":"cd {folder}/worktrees/ABC-1"}"#,
        ));
        assert_eq!(
            bash.paths_in(&rig.ctx(), &into),
            vec![sys::brand::fill("{folder}/worktrees/ABC-1")]
        );
        bash.run(&rig.ctx(), &into).unwrap();
        let make = args(r#"{"command":"make","timeout":300000}"#);
        assert_eq!(bash.paths_in(&rig.ctx(), &make), vec![worktree.clone()]);
        let mut other = rig.ctx();
        other.agent = "explore-1";
        assert!(bash.paths_in(&other, &make).is_empty());
        assert_eq!(bash.run(&rig.ctx(), &make).unwrap(), "built");
        let calls = rig.shell.calls.lock().unwrap();
        assert_eq!(
            (calls[1].1.as_str(), calls[1].2),
            (worktree.as_str(), 300_000)
        );
        assert!(
            Bash::default()
                .paths_in(&rig.ctx(), &args(r#"{"command":"ls"}"#))
                .is_empty()
        );
        assert!(!Bash::default().edits());
    }

    #[test]
    fn a_background_command_returns_its_task_id_at_once() {
        let rig = Rig::new();
        let input = args(r#"{"command":"npm start","run_in_background":true}"#);
        let bash = Bash::default();
        let out = bash.run(&rig.ctx(), &input).unwrap();
        assert!(out.starts_with("Started bg_1 in the background."));
        let started = rig.shell.started.lock().unwrap();
        assert_eq!(started[0], ("npm start".into(), "/work".into()));
        assert!(!bash.read_only_for(&input));
        assert!(bash.read_only_for(&args(r#"{"command":"git status"}"#)));
    }
}

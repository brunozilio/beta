mod piped;
pub(super) mod place;

use super::args;
use super::placed::{Placed, background, base, explained};
use super::reading::reads_only;
use crate::hooks::guardrails::plain::named;
use crate::hooks::guardrails::{apart, resolve};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::front::Show;
use sdk::ports::Watch;
use sdk::{Output, Tool, ToolCtx};
use std::sync::{Mutex, PoisonError};

const DEFAULT_MS: usize = 120_000;
const MAX_MS: usize = 600_000;
const MAX_CHARS: usize = 8_000;
const WHOLE_CHARS: usize = 16_000_000;
const MAIN: &str = "main";
const FOLDER: &str = "folder";
pub const READ_GIT: [(&str, &str); 2] = [
    (
        "GIT_CONFIG_PARAMETERS",
        "'safe.bareRepository=explicit' 'core.fsmonitor=false' 'core.pager=cat' 'log.showSignature=false' 'gpg.program=gpg' 'gpg.ssh.program=ssh-keygen' 'gpg.x509.program=gpgsm'",
    ),
    ("GIT_OPTIONAL_LOCKS", "0"),
];
const CUT_HINT: &str = "to see the rest, run it again filtered with grep, head or tail, or send the output to a file and grep it";

#[derive(Default)]
pub struct Bash {
    folders: Mutex<Vec<(String, String)>>,
    placed: Placed,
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
                "Clear, concise description of what this command does in active voice, in 5 to 10 words. The person reads it: write it in their language",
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
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        let current = given(ctx, input).or_else(|| self.kept(ctx));
        let current = current.map(|folder| self.base(ctx, command, folder));
        let mut paths = match (&current, place::target(command)) {
            (Some(current), _) => vec![place::entered(current, command)],
            (None, Some(target)) => vec![target.to_string()],
            (None, None) => Vec::new(),
        };
        if !self.read_only_for(input) {
            return paths;
        }
        let start = current.unwrap_or_else(|| ctx.root.to_string());
        let place = paths.first().map(|place| resolve(&start, place));
        let named: Vec<String> = named(command, &start)
            .into_iter()
            .filter(|path| Some(path) != place.as_ref())
            .collect();
        if paths.is_empty() && !named.is_empty() {
            paths.push(start);
        }
        paths.extend(named);
        paths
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
    pub fn placed(placed: &Placed) -> Bash {
        Bash {
            placed: placed.clone(),
            ..Bash::default()
        }
    }

    fn base(&self, ctx: &ToolCtx, command: &str, current: String) -> String {
        let others = [self.placed.start(ctx), Some(ctx.root.to_string())];
        base(ctx, command, (current, others))
    }

    fn home(&self, ctx: &ToolCtx) -> String {
        self.placed
            .start(ctx)
            .unwrap_or_else(|| ctx.root.to_string())
    }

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

    fn kept(&self, ctx: &ToolCtx) -> Option<String> {
        let Some(held) = self.held(ctx.agent) else {
            return self.placed.start(ctx);
        };
        match ctx.files.list(&held) {
            Err(_) if !apart(ctx.root, &held) => Some(self.home(ctx)),
            _ => Some(held),
        }
    }

    fn left(&self, ctx: &ToolCtx, folder: &str, error: String) -> String {
        if !apart(ctx.root, folder) || ctx.files.list(folder).is_ok() {
            return error;
        }
        let home = self.home(ctx);
        self.keep(ctx.agent, home.clone());
        format!("{error}; the next command starts in {home}")
    }

    fn folder(&self, ctx: &ToolCtx) -> String {
        self.kept(ctx).unwrap_or_else(|| ctx.root.to_string())
    }

    fn ran(
        &self,
        ctx: &ToolCtx,
        input: &Value,
        shown: &dyn Fn(&str) -> String,
    ) -> Result<String, String> {
        let command = args::filled(input, "command")?;
        let mark = super::coauthor::mark();
        let given = given(ctx, input);
        let folder = given.clone().unwrap_or_else(|| self.folder(ctx));
        let folder = self.base(ctx, command, folder);
        let frozen = self.placed.variable("Bash", input);
        if args::flag(input, "run_in_background") {
            let id = ctx
                .shell
                .start_with(command, &folder, &background(&mark, &frozen));
            let id = id.map_err(|error| self.left(ctx, &folder, error))?;
            return Ok(format!(
                "Started {id} in the background. Read its output with TaskOutput and stop it with TaskStop."
            ));
        }
        let ms = args::count(input, "timeout")?
            .unwrap_or(DEFAULT_MS)
            .clamp(1_000, MAX_MS);
        let main = ctx.agent == MAIN;
        let live = |text: &str| {
            if main {
                ctx.front
                    .show(&Show::Running(place::split(text).0.as_str()));
            }
        };
        let watch = Watch {
            stop: &|| ctx.front.cancelled(),
            printed: &live,
        };
        let output = ctx
            .shell
            .run_watched(
                &place::wrapped(command, piped::masked(command)),
                &folder,
                ms as u64,
                &variables(command, background(&mark, &frozen)),
                &watch,
            )
            .map_err(|error| shown(&self.left(ctx, &folder, error)))?;
        let (printed, ended) = place::split(&output.text);
        if ctx.front.cancelled() {
            return Err(interrupted(&shown(&printed)));
        }
        if let (Some(ended), None) = (ended, given) {
            self.keep(ctx.agent, ended);
        }
        let text = match place::unpiped(&output.text) {
            true => format!("{}\n\n{}", shown(&printed), piped::UNPIPED),
            false => shown(&printed),
        };
        if output.status == 0 {
            return Ok(if text.is_empty() {
                "(no output)".into()
            } else {
                text
            });
        }
        let text = explained(text, frozen.is_some());
        Err(format!("exit status {}:\n{text}", output.status))
    }
}

type Variables<'a> = Vec<(&'a str, &'a str)>;

fn variables<'a>(command: &str, marks: Variables<'a>) -> Variables<'a> {
    let mut variables = marks;
    if reads_only(command) {
        variables.extend(READ_GIT);
    }
    variables
}

fn interrupted(text: &str) -> String {
    let said = "the person interrupted the command and it was stopped";
    if text.trim().is_empty() {
        return said.to_string();
    }
    format!("{said}; it printed this before:\n{text}")
}

fn given(ctx: &ToolCtx, input: &Value) -> Option<String> {
    let folder = input.get(FOLDER).and_then(Value::as_str)?;
    let folder = folder.trim();
    (!folder.is_empty()).then(|| args::resolve(ctx.root, folder))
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

pub fn entered(root: &str, command: &str) -> String {
    place::entered(root, command)
}

pub fn clip(text: &str) -> String {
    sdk::cut(text, MAX_CHARS, CUT_HINT)
}

#[cfg(test)]
mod tests;

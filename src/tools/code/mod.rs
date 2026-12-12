mod node;
mod script;

use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use node::Node;
use script::{Ran, Stop};
use sdk::ports::{Files, Shell};
use sdk::{Calls, Output, Tool, ToolCtx};
use std::sync::{Mutex, PoisonError};

pub const SWITCH: &str = "code_mode";
const RECENT: &str = "node -p \"+process.versions.node.split('.')[0] >= 22\"";
const CHECK_MS: u64 = 5_000;
const DEFAULT_SECONDS: usize = 120;
const MAX_SECONDS: usize = 600;
const PART_CHARS: usize = 30_000;
const CUT_HINT: &str = "return less: count, filter or slice inside the script, or keep the value in a variable and return part of it in the next script";
const ALONE: &str =
    "a script runs only from a conversation that lends it the other tools; call the tools directly";
const CANCELLED: &str =
    "the person stopped the script; calls it finished stay done and its kept values are gone";

const DESCRIPTION: &str = "Run a JavaScript script that calls the other tools, so several steps take one call and only what the script returns reaches you. Use it to look in several places at once, to filter or count a long output, to make the same change in many files, or to chain steps where one result feeds the next.

The script is the body of an async function: `await` anywhere and `return` what you want to read. Every other tool is a function of the same name that takes its usual arguments as one object and resolves to its text, throwing an Error with that text when the call fails: `await read_file({path: 'src/main.rs'})`. Calls started together run together when they only read: `await Promise.all([...])`. Shell commands: ``await $`git log --oneline -5` `` resolves to the output and throws on a non-zero exit; a value put in `${}` is quoted for you; `.nothrow()` resolves to {ok, status, text} instead; `.lines()` and `.json()` parse the output; `.cwd(folder)` and `.timeout(seconds)` set the folder and the time limit. Inside a script a command's output arrives whole, not cut.

`log(...)` adds a line to what you read; `preview(value, n)` gives the first n characters (200 by default); `sleep(ms)` waits; `tools()` lists the tools and `describe(name)` gives one's arguments.

Every call is judged as if you made it: the same permissions, guardrails and approvals apply, and the person sees each call. The script reaches no file, process or network except through these calls.

A value assigned without `const`, `let` or `var` (`files = await ...`) is kept for the next scripts of this conversation; a declared one lives only in its script. What you return and log is cut at 30,000 characters each and stays in your context, so return counts, matches and short slices, and keep the rest in a variable. The script stops after `timeout` seconds of its own running time (default 120, at most 600); time inside tool calls and approvals does not count. A stopped script loses the kept values.";

#[derive(Default)]
pub struct Code {
    node: Mutex<Option<Node>>,
}

pub fn switched_on(value: Option<&Value>) -> bool {
    !matches!(value, Some(Value::Bool(false)))
}

pub fn runnable(files: &dyn Files, shell: &dyn Shell, path: &str, folder: &str) -> bool {
    let mut folders = path.split(':').filter(|each| !each.is_empty());
    if !folders.any(|each| files.exists(&format!("{each}/node"))) {
        return false;
    }
    let ran = shell.run(RECENT, folder, CHECK_MS);
    ran.is_ok_and(|output| output.status == 0 && output.text.trim() == "true")
}

impl Tool for Code {
    fn name(&self) -> &'static str {
        "code"
    }

    fn description(&self) -> &'static str {
        DESCRIPTION
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required(
                "code",
                Schema::String,
                "The script: the body of an async function",
            ),
            optional(
                "timeout",
                Schema::Integer,
                "Seconds the script may run on its own, tool calls aside (default 120, maximum 600)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn calls_tools(&self) -> bool {
        true
    }

    fn preview(&self, _ctx: &ToolCtx, args: &Value) -> Option<String> {
        args.get("code").and_then(Value::as_str).map(str::to_string)
    }

    fn run(&self, _ctx: &ToolCtx, _args: &Value) -> Result<String, String> {
        Err(ALONE.to_string())
    }

    fn run_calling(
        &self,
        ctx: &ToolCtx,
        args: &Value,
        calls: &dyn Calls,
    ) -> Result<Output, String> {
        let code = args::filled(args, "code")?;
        let seconds = args::count(args, "timeout")?
            .unwrap_or(DEFAULT_SECONDS)
            .clamp(1, MAX_SECONDS);
        let mut held = self.node.lock().unwrap_or_else(PoisonError::into_inner);
        if held.is_none() {
            *held = Some(Node::start(ctx.shell, ctx.root)?);
        }
        let node = held.as_mut().ok_or(ALONE)?;
        match script::run(node, ctx.front, calls, code, seconds as u64 * 1000) {
            Ok(ran) => answer(&ran),
            Err(stop) => {
                *held = None;
                Err(stopped(stop))
            }
        }
    }
}

fn stopped(stop: Stop) -> String {
    match stop {
        Stop::Cancelled => CANCELLED.to_string(),
        Stop::Late(seconds) => format!(
            "the script ran past {seconds} seconds of its own and was stopped; calls it finished stay done and its kept values are gone. Do less in one script, or pass a longer timeout"
        ),
        Stop::Broken(error) => format!(
            "the script runner stopped ({error}); kept values are gone, run the script again"
        ),
    }
}

fn part(tag: &str, text: &str) -> String {
    format!(
        "<{tag}>\n{}\n</{tag}>",
        sdk::cut(text, PART_CHARS, CUT_HINT)
    )
}

fn answer(ran: &Ran) -> Result<Output, String> {
    let mut parts = Vec::new();
    if !ran.logs.is_empty() {
        parts.push(part("log", &ran.logs.join("\n")));
    }
    if let Some(error) = &ran.error {
        parts.push(part("error", error));
        return Err(parts.join("\n"));
    }
    let result = ran
        .result
        .as_deref()
        .unwrap_or("(the script returned nothing)");
    parts.push(part("result", result));
    Ok(Output::from(parts.join("\n")))
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

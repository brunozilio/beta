mod node;
mod script;

use super::args;
use json::Value;
use json::schema::{Schema, optional, required};
use node::Node;
use script::{Ran, Stop};
use sdk::ports::{Files, Shell};
use sdk::{Calls, Output, Tool, ToolCtx};
use std::sync::{Arc, Mutex, PoisonError};

pub const SWITCH: &str = "code_mode";
const RECENT: &str = "node -p \"+process.versions.node.split('.')[0] >= 22\"";
const CHECK_MS: u64 = 5_000;
const DEFAULT_MS: usize = 30_000;
const MAX_MS: usize = 600_000;
const PART_CHARS: usize = 30_000;
const CUT_HINT: &str = "return less: count, filter or slice inside the script, or keep the value in a variable and return part of it in the next script";
const ALONE: &str =
    "a script runs only from a conversation that lends it the other tools; call the tools directly";
const CANCELLED: &str =
    "the person stopped the script; calls it finished stay done and its kept values are gone";
const DIRECT: [&str; 10] = [
    "REPL",
    "AskUserQuestion",
    "ExitPlanMode",
    "Present",
    "TodoWrite",
    "Agent",
    "SendMessage",
    "ListAgents",
    "Advisor",
    "Skill",
];

const DESCRIPTION: &str = "Execute JavaScript to read, write and edit files, run shell commands and call the other tools, so several steps take one call and only what the script returns reaches you. Use it to look in several places at once, to filter or count a long output, to make the same change in many files, or to chain steps where one result feeds the next.

How scripts run: your scripts run in one persistent context and start in the order you send them. `await` works anywhere. A script's output is its last expression's value plus anything it `log(...)`s along the way; `return` works too. What it returns is added to your context and stays there; values stay in the context whether you return them or not, so return what you want to read now and keep the rest in variables to slice or search later. Variables, functions and classes declared at the top of a script persist across scripts. `eval` and the `Function` constructor are off.

What a call costs: mostly what it returns, which stays in your context for every later step. About 150 lines of output cost as much as one more call. So search first and print ranges of long files, summarise data files and logs inside the script (counts, shapes, the odd rows), and after an edit return the failing tests and `git diff --stat` unless you mean to review the diff. To keep a long output out of your context, return `preview(out)` or `preview(out, 2000)`.

Every tool call a script makes is judged as if you made it: the same permissions, guardrails and approvals apply, and the person sees each call. The script reaches no file, process or network except through these calls. Calls started together run together when they only read: `await Promise.all([...])`.

The globals of a script, as TypeScript declarations:
declare function $(strings: TemplateStringsArray, ...values: unknown[]): ShellPromise;
declare function $(cmd: string, timeoutMs?: number): ShellPromise;
declare namespace $ { function escape(s: string): string; const ShellError: new (out: ShellOutput) => ShellError; }
interface ShellPromise extends Promise<ShellOutput> { nothrow(): ShellPromise; throws(on: boolean): ShellPromise; quiet(): ShellPromise; timeout(ms: number): ShellPromise; cwd(dir: string): ShellPromise; env(vars: Record<string, string>): ShellPromise; text(): Promise<string>; lines(): Promise<string[]>; json(): Promise<unknown>; }
interface ShellOutput { stdout: string; stderr: string; exitCode: number | null; output: string; truncated: boolean; whole: boolean; error?: string; text(): string; lines(): string[]; json(): unknown; }
interface ShellError extends Error { stdout: string; stderr: string; exitCode: number | null; }
declare function edit(path: string, old: string, next: string, opts?: {all?: boolean; soft?: boolean}): Promise<{ok: boolean; replacements: number; error?: string}>;
declare function edit(path: string, edits: [old: string, next: string][], opts?: {all?: boolean; soft?: boolean}): Promise<{ok: boolean; replacements: number; error?: string}>;
declare function write(path: string, content: string): Promise<number>;
declare function file(path: string): {name: string; text(): Promise<string>; json(): Promise<unknown>; lines(): Promise<string[]>; exists(): Promise<boolean>; slice(offset?: number, limit?: number): Promise<string>};
declare function sleep(ms: number): Promise<void>;
declare function preview(value: unknown, n?: number): string;
declare function log(...args: unknown[]): void;
declare const self: typeof globalThis;
declare var console: {log, info, debug, warn, error: (...args: unknown[]) => void; tail(n?: number): string; buffer(): string; dropped(): number};
declare function searchTools(query: string, max?: number): Promise<{name: string; about: string; input: string}[] | {error: string}>;
declare function describeTool(name: string): Promise<{name: string; description: string; inputSchema: object} | {error: string}>;

A shell command's stderr is merged into its stdout, and a script gets the whole output, not cut. `$` throws a ShellError on a non-zero exit unless `.nothrow()`; a value in `${}` is quoted for you. `console` is not delivered with the result; `log` is. Every other tool is a function of its own name taking its usual arguments as one object, throwing an Error with its text when the call fails. Read resolves to {file: {filePath, content, numLines, startLine, totalLines}}, Glob to {filenames, numFiles, truncated}, Grep to {mode, filenames, numFiles} or, by output_mode, {mode, content, numLines} or {mode, content, numFiles, numMatches}, Bash to {stdout, stderr, interrupted}, Edit to {filePath, oldString, newString, replaceAll, replacements}, Write to {filePath, content}, and any other tool to its text: `const { file } = await Read({file_path: 'src/main.rs'})`. The script stops after `timeout` milliseconds of its own running time (default 30000, at most 600000); time inside tool calls and approvals does not count. A stopped script loses the values kept.";

type Runner = Arc<Mutex<Option<Node>>>;

#[derive(Default)]
pub struct Code {
    runners: Mutex<Vec<(String, Runner)>>,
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
        "REPL"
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

    fn absorbs(&self, name: &str) -> bool {
        !DIRECT.contains(&name)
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
        let ms = args::count(args, "timeout")?
            .unwrap_or(DEFAULT_MS)
            .clamp(1_000, MAX_MS);
        let runner = self.runner(ctx.agent);
        let mut held = runner.lock().unwrap_or_else(PoisonError::into_inner);
        if held.is_none() {
            *held = Some(Node::start(ctx.shell, ctx.root)?);
        }
        let node = held.as_mut().ok_or(ALONE)?;
        match script::run(node, ctx.front, calls, code, ms as u64) {
            Ok(ran) => answer(&ran),
            Err(stop) => {
                *held = None;
                Err(stopped(stop))
            }
        }
    }
}

impl Code {
    fn runner(&self, agent: &str) -> Runner {
        let mut runners = self.runners.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, found)) = runners.iter().find(|(owner, _)| owner == agent) {
            return Arc::clone(found);
        }
        let made = Arc::new(Mutex::new(None));
        runners.push((agent.to_string(), Arc::clone(&made)));
        made
    }
}

fn stopped(stop: Stop) -> String {
    match stop {
        Stop::Cancelled => CANCELLED.to_string(),
        Stop::Late(ms) => format!(
            "the script ran past {ms} milliseconds of its own and was stopped; calls it finished stay done and its kept values are gone. Do less in one script, or pass a longer timeout"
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

fn wrapped(parts: &[String]) -> String {
    format!("<repl-output>\n{}\n</repl-output>", parts.join("\n"))
}

fn answer(ran: &Ran) -> Result<Output, String> {
    let mut parts = Vec::new();
    if !ran.logs.is_empty() {
        parts.push(part("log", &ran.logs.join("\n")));
    }
    if let Some(error) = &ran.error {
        parts.push(part("error", error));
        return Err(wrapped(&parts));
    }
    let result = ran.result.as_deref().unwrap_or("undefined");
    parts.push(part("result", result));
    Ok(Output::from(wrapped(&parts)))
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

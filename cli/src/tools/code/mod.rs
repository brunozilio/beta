mod node;
mod output;
mod runner;
mod script;
mod watch;

use super::args;
use crate::hooks::reminders::Reminded;
use json::Value;
use json::schema::{Schema, optional, required};
use node::Node;
use runner::Runner;
use script::Ended;
use sdk::ports::{Files, Shell};
use sdk::{Calls, Output, Tool, ToolCtx};
use std::sync::{Arc, Mutex, PoisonError};

pub const SWITCH: &str = "code_mode";
const RECENT: &str = "node --permission -p \"+process.versions.node.split('.')[0] >= 22\"";
const CHECK_MS: u64 = 5_000;
const DEFAULT_MS: usize = 30_000;
const MAX_MS: usize = 600_000;
const ALONE: &str =
    "a script runs only from a conversation that lends it the other tools; call the tools directly";
const DIRECT: [&str; 10] = [
    "REPL",
    "AskUserQuestion",
    "ExitPlanMode",
    "TodoWrite",
    "Agent",
    "SendMessage",
    "ListAgents",
    "Advisor",
    "Skill",
    "WebSearch",
];
const SCREEN: [&str; 24] = [
    "request_access",
    "list_granted_applications",
    "screenshot",
    "zoom",
    "left_click",
    "double_click",
    "triple_click",
    "right_click",
    "middle_click",
    "left_click_drag",
    "mouse_move",
    "left_mouse_down",
    "left_mouse_up",
    "cursor_position",
    "scroll",
    "type",
    "key",
    "hold_key",
    "wait",
    "open_application",
    "switch_display",
    "read_clipboard",
    "write_clipboard",
    "computer_batch",
];

const DESCRIPTION: &str = "Execute JavaScript to read, write and edit files, run shell commands and call the other tools, so several steps take one call and only what the script returns reaches you. Use it to look in several places at once, to filter or count a long output, to make the same change in many files, or to chain steps where one result feeds the next.

How scripts run: your scripts run in one persistent context and start in the order you send them. `await` works anywhere. A script's output is its last expression's value plus anything it `log(...)`s along the way; `return` works too. What it returns is added to your context and stays there; values stay in the context whether you return them or not, so return what you want to read now and keep the rest in variables to slice or search later. Variables, functions and classes declared at the top of a script persist across scripts. `eval` and the `Function` constructor are off.

What a call costs: mostly what it returns, which stays in your context for every later step. About 150 lines of output cost as much as one more call. So search first and print ranges of long files, summarise data files and logs inside the script (counts, shapes, the odd rows), and after an edit return the failing tests and `git diff --stat` unless you mean to review the diff. To keep a long output out of your context, return `preview(out)` or `preview(out, 2000)`.

Every tool call a script makes is judged as if you made it: the same permissions, guardrails and approvals apply, and the person sees each call. The script reaches no file, process or network except through these calls: there is no `process`, `require`, `import` or `fetch`; use `$` for the shell and the tool functions for the rest. Calls started together run together when they only read: `await Promise.all([...])`.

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

A shell command's stderr is merged into its stdout, and a script gets the whole output, not cut. `$` throws a ShellError on a non-zero exit unless `.nothrow()`, and always when the command never ran (refused by a guardrail or the person, or invalid), with the reason in its message and `stderr`; a value in `${}` is quoted for you. Every `$` starts in the project root, or in the folder `.cwd(dir)` names, relative to the root: a `cd` inside one command does not carry to the next, and file paths are relative to the root too. `console` is not delivered with the result; `log` is. Every other tool is a function of its own name taking its usual arguments as one object, throwing an Error with its text when the call fails. Read resolves to {file: {filePath, content, numLines, startLine, totalLines}}, Glob to {filenames, numFiles, truncated}, Grep to {mode, filenames, numFiles} or, by output_mode, {mode, content, numLines} or {mode, content, numFiles, numMatches}, Bash to {stdout, stderr, interrupted}, Edit to {filePath, oldString, newString, replaceAll, replacements}, Write to {filePath, content}, and any other tool to its text: `const { file } = await Read({file_path: 'src/main.rs'})`. A script still running after `timeout` milliseconds of its own running time (default 30000, at most 600000; time inside tool calls and approvals does not count) moves to the background and the call returns a receipt: do not send it again. It runs on for up to two hours; the tool calls it makes there wait until you call REPL again (any code, such as `null`), and its result comes with your next message or REPL call. Escape stops every script, and a stopped runner loses the values kept.";

type Shared = Arc<Mutex<Runner>>;

#[derive(Clone, Default)]
pub struct Runners(Arc<Mutex<Vec<(String, Shared)>>>);

impl Runners {
    fn of(&self, agent: &str) -> Shared {
        let mut runners = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, found)) = runners.iter().find(|(owner, _)| owner == agent) {
            return Arc::clone(found);
        }
        let made = Arc::new(Mutex::new(Runner::default()));
        runners.push((agent.to_string(), Arc::clone(&made)));
        made
    }
}

#[derive(Default)]
pub struct Code {
    runners: Runners,
}

pub fn pair() -> (Box<dyn Tool>, Reminded) {
    let runners = Runners::default();
    let watch = watch::Background {
        runners: runners.clone(),
    };
    (Box::new(Code { runners }), watch.reminded())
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
            required("code", Schema::String, "The JavaScript to run"),
            optional(
                "description",
                Schema::String,
                "Clear, concise description of what this script does in active voice, in 5 to 10 words. The person reads it: write it in their language",
            ),
            optional(
                "timeout",
                Schema::Integer,
                "Milliseconds of the script's own running time before it moves to the background; time inside the tool calls it awaits does not count (default 30000, max 600000)",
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
        !DIRECT.contains(&name) && !SCREEN.contains(&name)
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
            .clamp(1_000, MAX_MS) as u64;
        let shared = self.runners.of(ctx.agent);
        let mut runner = shared.lock().unwrap_or_else(PoisonError::into_inner);
        runner.expire(ctx.clock.now_ms());
        if runner.node.is_none() {
            runner.node = Some(Node::start(ctx.shell, ctx.root)?);
        }
        let ran = script::drain(&mut runner, ctx.front, calls)
            .and_then(|()| script::run(&mut runner, ctx.front, calls, code, ms));
        let earlier = std::mem::take(&mut runner.finished);
        match ran {
            Ok(Ended::Done(ran)) => output::joined(earlier, output::rendered(&ran)),
            Ok(Ended::Moved(id)) => {
                let until_ms = ctx.clock.now_ms() + runner::BACKGROUND_MS;
                runner.detached.push(runner::Detached { id, until_ms });
                output::joined(earlier, (output::receipt(id, ms), false))
            }
            Err(stop) => {
                runner.reset();
                Err(output::stopped(stop))
            }
        }
    }
}

#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

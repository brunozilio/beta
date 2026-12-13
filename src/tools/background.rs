use super::args;
use super::bash::clip;
use json::Value;
use json::schema::{Schema, optional};
use sdk::ports::Progress;
use sdk::{Tool, ToolCtx};

const WAIT_MS: usize = 30_000;
const MAX_WAIT_MS: usize = 600_000;

pub struct TaskOutput;

pub struct TaskStop;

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

fn id(input: &Value) -> Result<&str, String> {
    match args::filled(input, "task_id") {
        Ok(id) => Ok(id),
        Err(missing) => args::filled(input, "shell_id").map_err(|_| missing),
    }
}

fn waited(ctx: &ToolCtx, id: &str, ms: usize) -> Result<Progress, String> {
    let mut seen = ctx.shell.read(id)?;
    let mut left = ms / 1000;
    while seen.exit.is_none() && left > 0 && !ctx.front.cancelled() {
        ctx.clock.sleep(1);
        left -= 1;
        let more = ctx.shell.read(id)?;
        seen.text.push_str(&more.text);
        seen.exit = more.exit;
    }
    Ok(seen)
}

impl Tool for TaskOutput {
    fn name(&self) -> &'static str {
        "TaskOutput"
    }

    fn description(&self) -> &'static str {
        "Read what a background task printed since the last read and whether it still runs. With block (the default) it waits for the task to end, up to timeout milliseconds; with block false it answers at once."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            json::schema::required("task_id", Schema::String, "The task id to get output from"),
            optional(
                "block",
                Schema::Boolean,
                "Whether to wait for the task to end (default true)",
            ),
            optional(
                "timeout",
                Schema::Integer,
                "Most milliseconds to wait when blocking (default 30000, maximum 600000)",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let id = id(input)?;
        let block = !matches!(input.get("block"), Some(Value::Bool(false)));
        let ms = args::count(input, "timeout")?
            .unwrap_or(WAIT_MS)
            .min(MAX_WAIT_MS);
        let progress = match block {
            true => waited(ctx, id, ms)?,
            false => ctx.shell.read(id)?,
        };
        Ok(report(&progress))
    }
}

impl Tool for TaskStop {
    fn name(&self) -> &'static str {
        "TaskStop"
    }

    fn description(&self) -> &'static str {
        "Stop a running background task by its id, and everything it started. Returns what it printed since the last read."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            optional(
                "task_id",
                Schema::String,
                "The id of the background task to stop",
            ),
            optional(
                "shell_id",
                Schema::String,
                "Deprecated: use task_id instead",
            ),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn edits(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        Ok(report(&ctx.shell.stop(id(input)?)?))
    }
}

#[cfg(test)]
mod tests;

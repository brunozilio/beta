use super::Desk;
use crate::tools::args;
use crate::workflows::{checked, fresh_run};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};
use std::sync::Arc;

pub struct WorkflowRun(pub Arc<Desk>);
pub struct WorkflowSignal(pub Arc<Desk>);
pub struct WorkflowCancel(pub Arc<Desk>);

const TOLD: &str =
    "You are told when it ends; WorkflowStatus with this run says how it stands meanwhile.";

fn any() -> Schema {
    let kind = ("type".to_string(), Value::String("object".to_string()));
    Schema::Declared(Box::new(Value::Object(vec![kind])))
}

fn json_of(input: &Value, key: &str) -> String {
    input.get(key).cloned().unwrap_or(Value::Null).to_json()
}

fn started(desk: &Desk, ctx: &ToolCtx, words: &[&str]) -> Result<String, String> {
    desk.runner.start(ctx.shell, ctx.root, words)
}

impl Tool for WorkflowRun {
    fn name(&self) -> &'static str {
        "WorkflowRun"
    }

    fn description(&self) -> &'static str {
        "Start a run of a workflow of the workspace (.agents/workflows/<name>/) or of the person's own (~/.agents/workflows/<name>/). The run goes on in the background in the workflow engine, step by step: commands, agents and skills, durable timers and signals, retries. It ends, or waits for a timer or a signal, and survives this session. Pass `input`, a JSON object the steps read as `input`. A run started from a slash command gets {\"args\": \"<what followed the command>\"}."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("workflow", Schema::String, "The workflow's name"),
            optional("input", any(), "A JSON object the run starts with"),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let workflow = args::filled(input, "workflow")?.trim();
        let run = fresh_run(workflow, ctx.clock.now_ms(), &ctx.random.token(6));
        checked(&run)?;
        let given = json_of(input, "input");
        let job = started(
            &self.0,
            ctx,
            &["run", workflow, "--run", &run, "--input", &given],
        )?;
        Ok(format!(
            "Started the run {run} of {workflow} in the background (job {job}). {TOLD}"
        ))
    }
}

impl Tool for WorkflowSignal {
    fn name(&self) -> &'static str {
        "WorkflowSignal"
    }

    fn description(&self) -> &'static str {
        "Send a signal to a workflow run that waits for it (WorkflowStatus names the signals a run waits for), with an optional JSON object as payload the steps read as `signals.<name>`. The run goes on in the background."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("run", Schema::String, "The run's id"),
            required("name", Schema::String, "The signal's name"),
            optional("payload", any(), "A JSON object sent with the signal"),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let run = args::filled(input, "run")?.trim();
        checked(run)?;
        let name = args::filled(input, "name")?.trim();
        let payload = json_of(input, "payload");
        let words = ["signal", run, name, "--payload", &payload];
        let job = started(&self.0, ctx, &words)?;
        Ok(format!(
            "Sent {name} to {run}; it goes on in the background (job {job}). {TOLD}"
        ))
    }
}

impl Tool for WorkflowCancel {
    fn name(&self) -> &'static str {
        "WorkflowCancel"
    }

    fn description(&self) -> &'static str {
        "Cancel a workflow run: its finished steps that have an undo are undone, in reverse order."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![
            required("run", Schema::String, "The run's id"),
            optional("reason", Schema::String, "Why it is cancelled"),
        ])
    }

    fn read_only(&self) -> bool {
        false
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let run = args::filled(input, "run")?.trim();
        checked(run)?;
        let reason = input.get("reason").and_then(Value::as_str).unwrap_or("");
        let job = started(&self.0, ctx, &["cancel", run, "--reason", reason])?;
        Ok(format!(
            "Cancelling {run} in the background (job {job}). {TOLD}"
        ))
    }
}

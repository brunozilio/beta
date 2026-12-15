use super::Desk;
use crate::tools::args;
use crate::workflows::{Ledger, Record, checked, gathered};
use json::Value;
use json::schema::{Schema, optional, required};
use sdk::{Tool, ToolCtx};
use std::sync::Arc;

const LISTED: usize = 10;

pub struct WorkflowStatus(pub Arc<Desk>);
pub struct WorkflowCheck(pub Arc<Desk>);

fn listed(desk: &Desk, ctx: &ToolCtx) -> String {
    let found = gathered(
        ctx.files,
        &[ctx.root.to_string()],
        &desk.personal,
        &desk.runner.home,
    );
    let mut lines = vec!["Workflows:".to_string()];
    lines.extend(found.workflows.iter().map(|each| {
        let hint = match each.hint.is_empty() {
            true => String::new(),
            false => format!(" {}", each.hint),
        };
        format!(
            "- {}{hint}: {} ({})",
            each.name, each.description, each.folder
        )
    }));
    if found.workflows.is_empty() {
        lines.push("- none".to_string());
    }
    lines.extend(found.problems.iter().map(|problem| format!("- {problem}")));
    let ledger = Ledger {
        files: ctx.files,
        home: &desk.runner.home,
    };
    let records = ledger.records();
    lines.push(String::new());
    lines.push("Latest runs:".to_string());
    lines.extend(
        records
            .iter()
            .take(LISTED)
            .map(|each| format!("- {}", each.said())),
    );
    if records.is_empty() {
        lines.push("- none".to_string());
    }
    lines.join("\n")
}

impl Tool for WorkflowStatus {
    fn name(&self) -> &'static str {
        "WorkflowStatus"
    }

    fn description(&self) -> &'static str {
        "Without `run`, list the workflows this workspace and the person offer and the latest runs. With `run`, say how that run stands (running, waiting for a timer or a signal, completed with its output, failed with why) and what its steps did."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![optional("run", Schema::String, "A run's id")])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let run = input.get("run").and_then(Value::as_str).map(str::trim);
        let Some(run) = run.filter(|run| !run.is_empty()) else {
            return Ok(listed(&self.0, ctx));
        };
        checked(run)?;
        let ledger = Ledger {
            files: ctx.files,
            home: &self.0.runner.home,
        };
        let record: Record = ledger.record(run)?;
        Ok(format!(
            "{}\n\n{}",
            record.said(),
            ledger.log(run).trim_end()
        ))
    }
}

impl Tool for WorkflowCheck {
    fn name(&self) -> &'static str {
        "WorkflowCheck"
    }

    fn description(&self) -> &'static str {
        "Read a workflow and have the workflow engine check it without running it. Use it after writing or changing a workflow's WORKFLOW.md or flow.json, and fix what it reports before running it."
    }

    fn schema(&self) -> Schema {
        Schema::Object(vec![required(
            "workflow",
            Schema::String,
            "The workflow's name",
        )])
    }

    fn read_only(&self) -> bool {
        true
    }

    fn run(&self, ctx: &ToolCtx, input: &Value) -> Result<String, String> {
        let workflow = args::filled(input, "workflow")?.trim();
        let said = self
            .0
            .runner
            .ask(ctx.shell, ctx.root, &["check", workflow])?;
        let text = said.text.trim().to_string();
        match said.status {
            0 => Ok(text),
            _ => Err(text),
        }
    }
}

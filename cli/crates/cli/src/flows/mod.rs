mod approved;
mod args;
mod carry;
mod claim;
mod engine;
mod loaded;
mod serve;
mod spawn;
mod steps;

pub use approved::{current as approving, watched};
pub use args::{Asked, asked};
pub use spawn::{due, offset, triggered, waiting};

use builtin::workflows::{Ledger, Record};
use carry::{Start, again, asking, check, start};
use json::Value;
use std::io::Write;
use words::tr;

const LISTED: usize = 20;

fn out(text: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{text}");
}

pub fn help() -> String {
    tr!(
        "{0} workflow runs the workflows of {1}/workflows/<name>/ (a WORKFLOW.md and a flow.json) in the workflow engine, from a terminal, a script or the daemon.\n\n{0} workflow list\n  The workflows of the current folder and the latest runs.\n\n{0} workflow status <run>\n  How a run stands and what it did.\n\n{0} workflow check <name> [--folder <path>]\n  Reads the workflow and has the engine check it, without running it.\n\n{0} workflow run <name> [--input <json>] [--run <id>] [--folder <path>]\n  Starts a run and carries it on until it ends or waits for a timer or a signal.\n\n{0} workflow resume <run>\n  Carries on a run that waits for its timer or stopped on an error.\n\n{0} workflow signal <run> <name> [--payload <json>]\n  Sends a signal a run waits for, and carries it on.\n\n{0} workflow cancel <run> [--reason <text>]\n  Cancels a run and undoes its steps that have an undo.",
        sys::brand::name(),
        toolbox::brand::folder()
    )
}

fn listed(home: &str) -> Result<String, String> {
    let loaded = loaded::loaded(home, None)?;
    let mut lines: Vec<String> = loaded
        .found
        .workflows
        .iter()
        .map(|each| format!("{}  {}", each.name, each.description))
        .collect();
    lines.extend(loaded.found.problems.iter().cloned());
    if lines.is_empty() {
        lines.push(format!(
            "no workflow in {}/{}",
            loaded.folder,
            builtin::workflows::folder()
        ));
    }
    let files = local::files::Files;
    let records = Ledger {
        files: &files,
        home,
    }
    .records();
    let latest = records.iter().take(LISTED).map(Record::said);
    lines.extend(latest);
    Ok(lines.join("\n"))
}

fn status(home: &str, run: &str) -> Result<String, String> {
    let files = local::files::Files;
    let ledger = Ledger {
        files: &files,
        home,
    };
    let record: Record = ledger.record(run)?;
    Ok(format!(
        "{}\n\n{}",
        record.said(),
        ledger.log(run).trim_end()
    ))
}

pub fn run(asked: &Asked) -> Result<(), String> {
    let home = crate::app::startup::home()?;
    let said = match asked {
        Asked::Help => Ok(help()),
        Asked::List => listed(&home),
        Asked::Status(run) => status(&home, run),
        Asked::Check { name, folder } => check(&home, name, folder.as_deref()),
        Asked::Run {
            name,
            input,
            run,
            folder,
        } => {
            let given = Start {
                name,
                input,
                run: run.as_deref(),
                folder: folder.as_deref(),
            };
            start(&home, &given)
        }
        Asked::Resume(run) => again(&home, run, asking("run.resume", run, Vec::new())),
        Asked::Signal { run, name, payload } => {
            let more = vec![
                ("name", Value::String(name.clone())),
                ("payload", payload.clone()),
            ];
            again(&home, run, asking("run.signal", run, more))
        }
        Asked::Cancel { run, reason } => {
            let more = vec![("reason", Value::String(reason.clone()))];
            again(&home, run, asking("run.cancel", run, more))
        }
    };
    let said = said?;
    if matches!(
        asked,
        Asked::Help | Asked::List | Asked::Status(_) | Asked::Check { .. }
    ) {
        out(&said);
    }
    Ok(())
}

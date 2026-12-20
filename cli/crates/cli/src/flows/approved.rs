use super::loaded::loaded;
use builtin::watches::{Shelf, Watch};
use builtin::workflows::{Kind, Ledger, Record, Workflow};
use encoding::sha256::sha256_hex;
use json::Value;
use std::io::{BufRead, IsTerminal, Write};
use words::tr;

pub type Approve<'a> = &'a dyn Fn(&Record) -> bool;

fn subs(workflow: &Workflow) -> Vec<&str> {
    let nodes = workflow.definition.get("nodes").and_then(Value::as_array);
    let nodes = nodes.unwrap_or_default().iter();
    nodes
        .filter(|node| node.get("kind").and_then(Value::as_str) == Some("sub"))
        .filter_map(|node| node.get("workflow").and_then(Value::as_str))
        .collect()
}

fn reached<'a>(workflows: &[&'a Workflow]) -> Vec<&'a Workflow> {
    let mut reached: Vec<&Workflow> = workflows.iter().take(1).copied().collect();
    let mut at = 0;
    while let Some(workflow) = reached.get(at).copied() {
        for name in subs(workflow) {
            let known = reached.iter().any(|each| each.name == name);
            let found = workflows.iter().find(|each| each.name == name);
            if let Some(found) = found.filter(|_| !known) {
                reached.push(found);
            }
        }
        at += 1;
    }
    reached.sort_by(|a, b| a.name.cmp(&b.name));
    reached
}

fn kind(kind: &Kind) -> String {
    match kind {
        Kind::Run(line) => format!("run {line}"),
        Kind::Agent(agent) => format!("agent {agent}"),
        Kind::Skill(skill) => format!("skill {skill}"),
        Kind::Main => "main".to_string(),
    }
}

fn described(workflow: &Workflow) -> Value {
    let step = |(id, action): &(String, builtin::workflows::Action)| {
        Value::Array(vec![
            Value::String(id.clone()),
            Value::String(kind(&action.kind)),
            Value::String(action.prompt.clone()),
            Value::String(action.mode.clone()),
        ])
    };
    Value::Array(vec![
        Value::String(workflow.name.clone()),
        Value::Number(workflow.version as f64),
        workflow.definition.clone(),
        Value::Array(workflow.steps.iter().map(step).collect()),
    ])
}

pub fn digest(workflows: &[&Workflow]) -> String {
    let all = reached(workflows).into_iter().map(described).collect();
    sha256_hex(Value::Array(all).to_json().as_bytes())
}

pub fn changed(record: &Record) -> String {
    format!(
        "the workflow {} changed since run {} was started or last approved, and a run carries on only with the definition a person saw; check the change in its flow.json, then run `{} workflow resume {}` in a terminal to approve it, or put the files back as they were",
        record.workflow,
        record.run,
        sys::brand::name(),
        record.run
    )
}

pub fn held(record: &mut Record, workflows: &[&Workflow], approve: Approve) -> Result<(), String> {
    let now = digest(workflows);
    if record.digest.is_empty() || record.digest == now {
        record.digest = now;
        return Ok(());
    }
    if !approve(record) {
        return Err(changed(record));
    }
    record.digest = now;
    Ok(())
}

pub fn current(home: &str, (workflow, folder): (&str, &str)) -> Result<String, String> {
    let loaded = loaded(home, Some(folder))?;
    let mut all = vec![loaded.named(workflow)?];
    all.extend(loaded.others(workflow));
    Ok(digest(&all))
}

pub fn admitted(watch: &mut Watch, now: String) -> Result<(), String> {
    if watch.digest.is_empty() || watch.digest == now {
        watch.digest = now;
        return Ok(());
    }
    watch.paused = true;
    Err(format!(
        "the workflow {} changed since the watch {} was set up or last approved, so the watch did not start it and is paused; check the change in its flow.json, then resume the watch in /watch {} to approve the definition as it is then, or put the files back as they were",
        watch.workflow, watch.name, watch.name
    ))
}

pub fn watched(shelf: &Shelf, watch: &Watch) -> Result<(), String> {
    let now = current(shelf.home, (&watch.workflow, &watch.folder))?;
    let mut kept = watch.clone();
    let admitted = admitted(&mut kept, now);
    if kept != *watch {
        shelf.save(&kept)?;
    }
    admitted
}

pub fn stopped(home: &str, record: &mut Record, problem: String) -> String {
    let files = local::files::Files;
    let ledger = Ledger {
        files: &files,
        home,
    };
    record.status = "failed".to_string();
    record.failure = problem.clone();
    let _ = ledger.keep(record);
    let _ = ledger.note(&record.run, &problem);
    problem
}

pub fn asked(record: &Record) -> bool {
    let daemon = std::env::var(remote::process::within()).is_ok_and(|within| within == "daemon");
    if daemon || !std::io::stdin().is_terminal() {
        return false;
    }
    let mut out = std::io::stdout();
    let question = tr!(
        "The workflow {} changed since run {} was started or last approved. Carry it on with the new definition? [y/N] ",
        record.workflow,
        record.run
    );
    let _ = write!(out, "{question}");
    let _ = out.flush();
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    read.is_ok() && matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests;

use super::node::{Node, SLICE_MS};
use super::runner::Runner;
use json::Value;
use providers::obj;
use sdk::{Calls, Front};

pub(super) enum Stop {
    Cancelled,
    Broken(String),
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Ran {
    pub(super) logs: Vec<String>,
    pub(super) result: Option<String>,
    pub(super) error: Option<String>,
}

pub(super) enum Ended {
    Done(Ran),
    Moved(u64),
}

fn node(runner: &mut Runner) -> Result<&mut Node, Stop> {
    runner
        .node
        .as_mut()
        .ok_or_else(|| Stop::Broken("the runner is not running".to_string()))
}

fn serve(
    runner: &mut Runner,
    calls: &dyn Calls,
    message: &Value,
    current: Option<u64>,
) -> Result<Option<Ran>, Stop> {
    if let Some(done) = message.get("done") {
        let id = done.get("id").and_then(Value::as_f64).map(|id| id as u64);
        if id.is_some() && id == current {
            return Ok(Some(ran(done)));
        }
        runner.finish(done);
        return Ok(None);
    }
    if let Some(batch) = message.get("calls") {
        let answered = answered(calls, batch);
        node(runner)?
            .send(&obj! { "results" => answered })
            .map_err(Stop::Broken)?;
    }
    Ok(None)
}

pub(super) fn drain(runner: &mut Runner, front: &dyn Front, calls: &dyn Calls) -> Result<(), Stop> {
    while let Some(message) = runner.inbox.pop_front() {
        serve(runner, calls, &message, None)?;
    }
    while !runner.detached.is_empty() {
        if front.cancelled() {
            return Err(Stop::Cancelled);
        }
        let Some(message) = node(runner)?.heard().map_err(Stop::Broken)? else {
            return Ok(());
        };
        serve(runner, calls, &message, None)?;
    }
    Ok(())
}

pub(super) fn run(
    runner: &mut Runner,
    front: &dyn Front,
    calls: &dyn Calls,
    code: &str,
    limit_ms: u64,
) -> Result<Ended, Stop> {
    let id = runner.next;
    runner.next += 1;
    let started = obj! { "run" => code, "id" => id as f64, "tools" => listed(calls) };
    node(runner)?.send(&started).map_err(Stop::Broken)?;
    let mut spent = 0;
    loop {
        if front.cancelled() {
            return Err(Stop::Cancelled);
        }
        if spent >= limit_ms {
            return Ok(Ended::Moved(id));
        }
        let Some(message) = node(runner)?.heard().map_err(Stop::Broken)? else {
            spent += SLICE_MS;
            continue;
        };
        if let Some(done) = serve(runner, calls, &message, Some(id))? {
            return Ok(Ended::Done(done));
        }
    }
}

fn listed(calls: &dyn Calls) -> Value {
    let scripted = calls.tools().into_iter();
    let scripted = scripted.filter(|tool| !super::SCREEN.contains(&tool.name()));
    let tools = scripted.map(|tool| {
        obj! {
            "name" => tool.name(),
            "about" => tool.description(),
            "input" => tool.schema().to_json(),
        }
    });
    Value::Array(tools.collect())
}

fn answered(calls: &dyn Calls, batch: &Value) -> Value {
    let asked: Vec<(String, Value)> = batch
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|each| {
            let name = each.get("name").and_then(Value::as_str).unwrap_or_default();
            let input = each
                .get("input")
                .cloned()
                .unwrap_or(Value::Object(Vec::new()));
            (name.to_string(), input)
        })
        .collect();
    let outcomes = calls.call(&asked).into_iter().map(|outcome| match outcome {
        Ok(output) => obj! { "ok" => true, "text" => output.text },
        Err(text) => obj! { "ok" => false, "text" => text },
    });
    Value::Array(outcomes.collect())
}

pub(super) fn ran(done: &Value) -> Ran {
    let text = |key: &str| done.get(key).and_then(Value::as_str).map(str::to_string);
    let logs = done
        .get("logs")
        .and_then(Value::as_array)
        .unwrap_or_default();
    Ran {
        logs: logs
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        result: text("result"),
        error: text("error"),
    }
}

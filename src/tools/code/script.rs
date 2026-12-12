use super::node::{Node, SLICE_MS};
use crate::obj;
use json::Value;
use sdk::{Calls, Front};

pub(super) enum Stop {
    Cancelled,
    Late(u64),
    Broken(String),
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Ran {
    pub(super) logs: Vec<String>,
    pub(super) result: Option<String>,
    pub(super) error: Option<String>,
}

pub(super) fn run(
    node: &mut Node,
    front: &dyn Front,
    calls: &dyn Calls,
    code: &str,
    limit_ms: u64,
) -> Result<Ran, Stop> {
    let started = obj! { "run" => code, "tools" => listed(calls) };
    node.send(&started).map_err(Stop::Broken)?;
    let mut spent = 0;
    loop {
        if front.cancelled() {
            return Err(Stop::Cancelled);
        }
        if spent >= limit_ms {
            return Err(Stop::Late(limit_ms / 1000));
        }
        let Some(message) = node.heard().map_err(Stop::Broken)? else {
            spent += SLICE_MS;
            continue;
        };
        if let Some(done) = message.get("done") {
            return Ok(ran(done));
        }
        if let Some(batch) = message.get("calls") {
            let answered = answered(calls, batch);
            node.send(&obj! { "results" => answered })
                .map_err(Stop::Broken)?;
        }
    }
}

fn listed(calls: &dyn Calls) -> Value {
    let tools = calls.tools().into_iter().map(|tool| {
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

fn ran(done: &Value) -> Ran {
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

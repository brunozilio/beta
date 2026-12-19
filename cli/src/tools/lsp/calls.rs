use super::format::{Sources, listed, symbols};
use super::server::Server;
use super::target::{Target, at};
use json::Value;
use sdk::ToolCtx;

const CALLS: usize = 50;

pub fn prepared(ctx: &ToolCtx, server: &mut Server, target: &Target) -> Result<Vec<Value>, String> {
    let answer = server.ask(
        ctx,
        "textDocument/prepareCallHierarchy",
        Value::Object(at(target)),
    )?;
    Ok(listed(&answer))
}

fn located(item: &Value) -> Value {
    let range = item.get("selectionRange").or(item.get("range")).cloned();
    Value::Object(vec![
        (
            "name".into(),
            item.get("name").cloned().unwrap_or(Value::Null),
        ),
        (
            "kind".into(),
            item.get("kind").cloned().unwrap_or(Value::Null),
        ),
        (
            "location".into(),
            Value::Object(vec![
                (
                    "uri".into(),
                    item.get("uri").cloned().unwrap_or(Value::Null),
                ),
                ("range".into(), range.unwrap_or(Value::Null)),
            ]),
        ),
    ])
}

pub fn shown(ctx: &ToolCtx, items: &[Value]) -> String {
    let placed: Vec<Value> = items.iter().map(located).collect();
    symbols(&mut Sources::new(ctx.files, ctx.root), &placed, CALLS)
}

pub fn calls(
    ctx: &ToolCtx,
    server: &mut Server,
    target: &Target,
    incoming: bool,
) -> Result<String, String> {
    let Some(item) = prepared(ctx, server, target)?.into_iter().next() else {
        return Ok("no function or method at that position".to_string());
    };
    let (method, side) = match incoming {
        true => ("callHierarchy/incomingCalls", "from"),
        false => ("callHierarchy/outgoingCalls", "to"),
    };
    let params = Value::Object(vec![("item".into(), item)]);
    let answer = server.ask(ctx, method, params)?;
    let items: Vec<Value> = listed(&answer)
        .iter()
        .filter_map(|call| call.get(side).cloned())
        .collect();
    Ok(shown(ctx, &items))
}

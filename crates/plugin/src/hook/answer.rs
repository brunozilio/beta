use crate::codec::{Fields, get};
use json::Value;
use sdk::hook::HookResult;

pub fn put(result: &HookResult) -> Value {
    Fields::new()
        .with("context", &result.context)
        .with("show", &result.show)
        .with("block", &result.block)
        .with("confirm", &result.confirm)
        .with("allow", &result.allow)
        .done()
}

pub fn take(answer: &Value) -> Result<HookResult, String> {
    if matches!(answer, Value::Null) {
        return Ok(HookResult::default());
    }
    if answer.as_object().is_none() {
        return Err("a hook answers an object: context, show, block, confirm and allow".into());
    }
    Ok(HookResult {
        context: get(answer, "context")?,
        show: get(answer, "show")?,
        block: get(answer, "block")?,
        confirm: get(answer, "confirm")?,
        allow: answer.get("allow") == Some(&Value::Bool(true)),
        ..HookResult::default()
    })
}

use harness::workflow::Definitions;
use json::Value;
use sdk::workflow::Definition;
use sdk::workflow::fields::{Fields, object, string, unsigned};
use wire::workflow::codec::Wire;

pub(crate) fn register(definitions: &mut Definitions, params: &Value) -> Result<Value, String> {
    let fields = Fields::of(params, "workflow.register", &["definitions"])?;
    let given = Vec::<Definition>::take(fields.required("definitions")?)
        .map_err(|error| format!("workflow.register.definitions: {error}"))?;
    if given.is_empty() {
        return Err("workflow.register.definitions is empty; give at least one definition".into());
    }
    definitions.register(given)?;
    let kept = definitions.all().iter().map(|definition| {
        object(vec![
            ("name", string(&definition.name)),
            ("version", unsigned(u64::from(definition.version))),
        ])
    });
    Ok(object(vec![("registered", Value::Array(kept.collect()))]))
}

#[cfg(test)]
mod tests;

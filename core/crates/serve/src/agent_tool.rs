use json::Value;
use json::schema::{Field, Schema};
use wire::codec::{get, interned};

pub(crate) struct AgentTool {
    pub(crate) about: Option<&'static str>,
    pub(crate) options: Vec<Field>,
}

fn option(value: &Value) -> Result<Field, String> {
    let name: String = get(value, "name")?;
    let described: String = get(value, "description")
        .map_err(|error| format!("the Agent tool's option {name}: {error}"))?;
    let schema = match value.get("schema") {
        Some(schema @ Value::Object(_)) => schema.clone(),
        _ => {
            return Err(format!(
                "the Agent tool's option {name} has no schema; give the JSON Schema of its value as an object"
            ));
        }
    };
    Ok(Field {
        name,
        schema: Schema::Declared(Box::new(schema)),
        required: value.get("required") == Some(&Value::Bool(true)),
        description: interned(&described)?,
    })
}

pub(crate) fn taken(params: &Value) -> Result<AgentTool, String> {
    let given = params.get("agent_tool").unwrap_or(&Value::Null);
    let about: Option<String> = get(given, "description").unwrap_or(None);
    let options = match given.get("options") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(each)) => each.iter().map(option).collect::<Result<_, _>>()?,
        Some(_) => return Err("agent_tool.options must be a list".to_string()),
    };
    let about = about
        .filter(|about| !about.trim().is_empty())
        .map(|about| interned(&about))
        .transpose()?;
    Ok(AgentTool { about, options })
}

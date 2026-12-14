use super::model::{Action, Hook, When};
use json::Value;

fn hook(value: &Value) -> Result<Hook, String> {
    let when = match text(value, "on") {
        "prompt" => When::Prompt,
        "before_tool" => When::BeforeTool,
        "after_tool" => When::AfterTool,
        "stop" => When::Stop,
        other => {
            return Err(format!(
                "a hook has `on` set to `{other}`; use prompt, before_tool, after_tool or stop"
            ));
        }
    };
    let (command, agent) = (text(value, "command"), text(value, "agent"));
    let action = match (command.is_empty(), agent.is_empty()) {
        (false, true) => Action::Command(command.to_string()),
        (true, false) => Action::Agent {
            name: agent.to_string(),
            prompt: text(value, "prompt").to_string(),
        },
        _ => return Err("a hook needs either `command` or `agent`, not both".to_string()),
    };
    let (tool, folder) = (text(value, "tool"), text(value, "folder"));
    Ok(Hook {
        when,
        tool: (!tool.is_empty()).then(|| crate::tools::renamed::renamed(tool).to_string()),
        action,
        folder: (!folder.is_empty()).then(|| folder.to_string()),
    })
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn parse(value: Option<&Value>) -> Result<Vec<Hook>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items.iter().map(hook).collect(),
        Some(_) => Err("`hooks` must be a list".to_string()),
    }
}

#[cfg(test)]
mod tests;

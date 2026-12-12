use super::{Action, Hook, When};
use crate::codec::text;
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
        tool: (!tool.is_empty()).then(|| sdk::renamed(tool).to_string()),
        action,
        folder: (!folder.is_empty()).then(|| folder.to_string()),
    })
}

pub fn parse(value: Option<&Value>) -> Result<Vec<Hook>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items.iter().map(hook).collect(),
        Some(_) => Err("`hooks` must be a list".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::hooks::{Action, Hook, When};

    fn parsed(text: &str) -> Result<Vec<Hook>, String> {
        parse(Some(&json::parse(text).unwrap()))
    }

    #[test]
    fn a_command_hook_and_an_agent_hook_are_read() {
        let hooks = parsed(
            r#"[{"on":"before_tool","tool":"Bash","command":"./check"},
                {"on":"stop","agent":"explore","prompt":"Were the tests run?"}]"#,
        )
        .unwrap();
        assert_eq!(hooks[0].action, Action::Command("./check".to_string()));
        assert!(hooks[0].matches(When::BeforeTool, Some("Bash")));
        let old = parse(Some(
            &json::parse(r#"[{"on":"after_tool","tool":"edit_file","command":"fmt"}]"#).unwrap(),
        ))
        .unwrap();
        assert!(old[0].matches(When::AfterTool, Some("Edit")));
        assert!(!hooks[0].matches(When::BeforeTool, Some("Read")));
        assert!(!hooks[0].matches(When::AfterTool, Some("Bash")));
        assert!(hooks[1].matches(When::Stop, None));
    }

    #[test]
    fn a_hook_with_a_wrong_event_or_no_action_is_rejected_with_the_fix() {
        assert!(
            parsed(r#"[{"on":"sometimes","command":"x"}]"#)
                .unwrap_err()
                .contains("before_tool")
        );
        assert!(parsed(r#"[{"on":"stop"}]"#).is_err());
        assert!(parsed(r#"[{"on":"stop","command":"x","agent":"y"}]"#).is_err());
        assert!(parsed(r#"{"on":"stop"}"#).is_err());
        assert_eq!(parse(None), Ok(Vec::new()));
    }
}

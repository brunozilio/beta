use crate::codec::text;
use json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Prompt,
    BeforeTool,
    AfterTool,
    Stop,
}

impl When {
    pub fn name(self) -> &'static str {
        match self {
            When::Prompt => "prompt",
            When::BeforeTool => "before_tool",
            When::AfterTool => "after_tool",
            When::Stop => "stop",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Command(String),
    Agent { name: String, prompt: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    pub when: When,
    pub tool: Option<String>,
    pub action: Action,
}

impl Hook {
    pub fn matches(&self, when: When, tool: Option<&str>) -> bool {
        self.when == when
            && self
                .tool
                .as_deref()
                .is_none_or(|wanted| Some(wanted) == tool)
    }
}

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
    let tool = text(value, "tool");
    Ok(Hook {
        when,
        tool: (!tool.is_empty()).then(|| tool.to_string()),
        action,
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
    use super::{Action, When, parse};

    fn parsed(text: &str) -> Result<Vec<super::Hook>, String> {
        parse(Some(&json::parse(text).unwrap()))
    }

    #[test]
    fn a_command_hook_and_an_agent_hook_are_read() {
        let hooks = parsed(
            r#"[{"on":"before_tool","tool":"bash","command":"./check"},
                {"on":"stop","agent":"explore","prompt":"Were the tests run?"}]"#,
        )
        .unwrap();
        assert_eq!(hooks[0].action, Action::Command("./check".to_string()));
        assert!(hooks[0].matches(When::BeforeTool, Some("bash")));
        assert!(!hooks[0].matches(When::BeforeTool, Some("read_file")));
        assert!(!hooks[0].matches(When::AfterTool, Some("bash")));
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

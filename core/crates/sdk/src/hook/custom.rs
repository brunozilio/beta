use super::Event;
use json::Value;

pub const BUILT_IN: [&str; 23] = [
    "SessionStart",
    "SessionEnd",
    "SystemPrompt",
    "UserPromptSubmit",
    "SubagentStart",
    "SubagentStop",
    "PreModelCall",
    "ModelRequest",
    "ModelStream",
    "PostModelCall",
    "PreToolBatch",
    "PreToolUse",
    "PostToolUse",
    "StepEnd",
    "Stop",
    "TurnEnd",
    "ContextFull",
    "Compact",
    "ConversationRewritten",
    "MessagesAppended",
    "Idle",
    "SettingsSaved",
    "FolderAdded",
];

pub fn custom<'a>(name: &'a str, input: &'a Value) -> Result<Event<'a>, String> {
    if name.trim().is_empty() {
        return Err("an event needs a name; name the channel's own event".to_string());
    }
    if BUILT_IN.contains(&name) {
        return Err(format!(
            "{name} is an event the core fires itself; fire an event of the channel's own under another name"
        ));
    }
    Ok(Event::Custom { name, input })
}

#[cfg(test)]
mod tests;

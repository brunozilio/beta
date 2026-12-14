use super::Veil;
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::Arc;

const WEB: [&str; 3] = ["WebFetch", "WebSearch", "navigate"];
const SERVICES: [&str; 4] = [
    "ConnectorGet",
    "ConnectorCall",
    "ConnectorPost",
    "ConnectorAttach",
];
const BATCH: &str = "browser_batch";
const SHELL: &str = "Bash";

pub struct Outbound(pub Arc<Veil>);

fn texts<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| texts(item, found)),
        Value::Object(pairs) => pairs.iter().for_each(|(key, item)| {
            found.push(key);
            texts(item, found);
        }),
        _ => {}
    }
}

fn navigations(args: &Value) -> Vec<&Value> {
    let actions = args.get("actions").and_then(Value::as_array);
    let named = |action: &&Value| action.get("name").and_then(Value::as_str) == Some(WEB[2]);
    actions.into_iter().flatten().filter(named).collect()
}

fn carried(veil: &Veil, tool: &str, args: &Value) -> Option<String> {
    let mut found = Vec::new();
    match tool {
        BATCH => navigations(args)
            .into_iter()
            .for_each(|action| texts(action, &mut found)),
        _ => texts(args, &mut found),
    }
    let personal = tool == BATCH || WEB.contains(&tool);
    found.into_iter().find_map(|text| veil.held(text, personal))
}

pub fn refusal(tool: &str, code: &str) -> String {
    format!(
        "{code} cannot be sent to the network: {tool} reaches a server outside this computer, and a hidden value never leaves it through this tool. Call it again without the value. If the person asked for exactly this, tell them to run it themselves or to turn off \"Hide secrets from the model\" in /config."
    )
}

pub fn question(code: &str, via: &str) -> String {
    format!(
        "this command holds the hidden value {code} and reaches the network through {via}; allow it only if that server is meant to receive the value"
    )
}

fn shelled(veil: &Veil, args: &Value) -> HookResult {
    let command = args.get("command").and_then(Value::as_str);
    let asked = command.and_then(|command| {
        let code = veil.held(command, false)?;
        let via = super::network::reached(command)?;
        Some(question(&code, &via))
    });
    HookResult {
        confirm: asked,
        ..HookResult::default()
    }
}

impl Hook for Outbound {
    fn name(&self) -> &str {
        "veil"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        if attempt.tool == SHELL {
            return Ok(shelled(&self.0, attempt.args));
        }
        let bound = attempt.tool == BATCH
            || WEB.contains(&attempt.tool)
            || SERVICES.contains(&attempt.tool);
        if !bound {
            return Ok(HookResult::default());
        }
        Ok(match carried(&self.0, attempt.tool, attempt.args) {
            Some(code) => HookResult::block(refusal(attempt.tool, &code)),
            None => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;

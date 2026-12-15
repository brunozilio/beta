use super::Veil;
use super::handed::opaque;
use super::network::reached;
use super::written::{Place, targets};
use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::{Attempt, Past};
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
const WRITERS: [&str; 3] = ["Write", "Edit", "NotebookEdit"];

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

pub fn sent(path: &str, code: &str, via: &str) -> String {
    format!(
        "this command reaches the network through {via} and names {path}, where an earlier call of this session wrote the hidden value {code}; allow it only if that server is meant to receive the value"
    )
}

pub fn attached(tool: &str, path: &str, code: &str) -> String {
    format!(
        "{path} cannot be sent to the network: an earlier call of this session wrote the hidden value {code} into it, and {tool} reaches a server outside this computer. Call it again with another file. If the person asked for exactly this, tell them to send it themselves or to turn off \"Hide secrets from the model\" in /config."
    )
}

pub fn later(code: &str, to: &str, via: &str) -> String {
    format!(
        "this command reaches the network through {via}, and an earlier call of this session handed the hidden value {code} to `{to}`, which may have kept it or written it anywhere in another form; allow it only if what this command sends may hold the value"
    )
}

fn shelled(veil: &Veil, attempt: &Attempt) -> HookResult {
    let (Some(command), Some(written), Some(handed)) = (
        attempt.args.get("command").and_then(Value::as_str),
        veil.written(),
        veil.handed(),
    ) else {
        return HookResult::default();
    };
    let declared = attempt.paths.first().filter(|path| path.starts_with('/'));
    let place = Place {
        folder: declared.map_or(attempt.root, String::as_str),
        files: attempt.files,
    };
    let held = veil.held(command, false);
    let named = written.named(command, &place);
    let via = reached(command);
    let asked = match held.as_ref().or(named.as_ref().map(|(_, code)| code)) {
        Some(code) => {
            written.keep(&targets(command, &place), code);
            if let Some(to) = opaque(command) {
                handed.give(&veil.hide(&to), code);
            }
            via.map(|via| match (&held, &named) {
                (None, Some((path, code))) => sent(path, code, &via),
                _ => question(code, &via),
            })
        }
        None => via.and_then(|via| {
            let (to, code) = handed.doubted(command)?;
            Some(later(&code, &to, &via))
        }),
    };
    HookResult {
        confirm: asked,
        ..HookResult::default()
    }
}

pub fn ran(veil: &Veil, past: &Past) {
    let args = json::parse(&past.args).ok();
    let command = args.as_ref().and_then(|args| args.get("command"));
    let command = command.and_then(Value::as_str);
    let allowed = past.tool == SHELL && past.ok;
    if let (true, Some(handed), Some(command)) = (allowed, veil.handed(), command)
        && reached(command).is_some()
    {
        handed.pass(command);
    }
}

fn bound(veil: &Veil, attempt: &Attempt) -> HookResult {
    if let Some(code) = carried(veil, attempt.tool, attempt.args) {
        return HookResult::block(refusal(attempt.tool, &code));
    }
    let filed = veil
        .written()
        .and_then(|written| written.among(attempt.paths));
    match filed {
        Some((path, code)) => HookResult::block(attached(attempt.tool, &path, &code)),
        None => HookResult::default(),
    }
}

fn filed(veil: &Veil, attempt: &Attempt) {
    let code = carried(veil, attempt.tool, attempt.args);
    if let (Some(written), Some(code)) = (veil.written(), code) {
        written.keep(attempt.paths, &code);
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
        let network = attempt.tool == BATCH
            || WEB.contains(&attempt.tool)
            || SERVICES.contains(&attempt.tool);
        Ok(match attempt.tool {
            SHELL => shelled(&self.0, attempt),
            _ if network => bound(&self.0, attempt),
            tool if WRITERS.contains(&tool) => {
                filed(&self.0, attempt);
                HookResult::default()
            }
            _ => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;

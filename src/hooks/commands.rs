mod model;
mod parse;
mod run;

use json::Value;
use model::{Hook as Command, When};
use run::{Event as Asked, Place, Said, answer, run, string};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult};
use std::sync::Arc;

const EVENTS: [&str; 4] = ["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];
const BEFORE: &str = "context";

struct Commands {
    hooks: Arc<Vec<Command>>,
    home: String,
    event: &'static str,
}

pub fn hooks(
    home: &str,
    user: Option<&Value>,
    workspace: &Value,
) -> Result<Vec<Box<dyn Hook>>, String> {
    let mut listed =
        parse::parse(user).map_err(|error| format!("the hooks in the configuration: {error}"))?;
    let more = parse::parse(Some(workspace))
        .map_err(|error| format!("the hooks of the workspace: {error}"))?;
    listed.extend(more);
    let listed = Arc::new(listed);
    let made = |event| -> Box<dyn Hook> {
        Box::new(Commands {
            hooks: Arc::clone(&listed),
            home: home.to_string(),
            event,
        })
    };
    Ok(EVENTS.into_iter().map(made).collect())
}

pub fn insert(hooks: &mut Vec<Box<dyn Hook>>, commands: Vec<Box<dyn Hook>>) {
    let at = hooks.iter().position(|hook| hook.name() == BEFORE);
    let at = at.unwrap_or(hooks.len());
    hooks.splice(at..at, commands);
}

fn asked<'e>(event: &'e Event) -> Option<Asked<'e>> {
    let (when, tool, fields) = match event {
        Event::UserPromptSubmit { text, .. } => {
            (When::Prompt, None, vec![("prompt", string(text))])
        }
        Event::PreToolUse { attempt, .. } => (
            When::BeforeTool,
            Some(attempt.tool),
            vec![
                ("tool", string(attempt.tool)),
                ("args", attempt.args.clone()),
            ],
        ),
        Event::PostToolUse { past, text } => (
            When::AfterTool,
            Some(past.tool.as_str()),
            vec![
                ("tool", string(&past.tool)),
                ("args", json::parse(&past.args).unwrap_or(Value::Null)),
                ("ok", Value::Bool(past.ok)),
                ("result", string(text)),
            ],
        ),
        Event::Stop { answer } => (When::Stop, None, vec![("answer", string(answer))]),
        _ => return None,
    };
    Some(Asked { when, tool, fields })
}

impl Hook for Commands {
    fn name(&self) -> &str {
        "command_hooks"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Some(asked) = asked(event) else {
            return Ok(HookResult::default());
        };
        let when = asked.when;
        let place = Place {
            files: ctx.tools.files,
            shell: ctx.tools.shell,
            home: &self.home,
            root: ctx.root,
        };
        let agent = |name: &str, text: &str| match ctx.core.agent(name, text) {
            Ok(said) => answer(&said),
            Err(problem) => Said::Blocked(problem),
        };
        Ok(match (run(&self.hooks, asked, &place, &agent), when) {
            (Said::Blocked(reason), When::AfterTool) => HookResult::context(reason),
            (Said::Blocked(reason), _) => HookResult::block(reason),
            (Said::Context(text), When::Prompt | When::AfterTool) => HookResult::context(text),
            (Said::Context(_) | Said::Quiet, _) => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;

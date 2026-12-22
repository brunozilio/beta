use super::Trail;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::Arc;

const EVENTS: [&str; 7] = [
    "SessionStart",
    "SessionEnd",
    "PostToolUse",
    "SubagentStart",
    "Compact",
    "ConversationRewritten",
    "FolderAdded",
];

const CONTAINER: &str = "container";

struct Acts {
    trail: Arc<Trail>,
    event: &'static str,
}

pub(super) fn hooks(trail: &Arc<Trail>) -> Vec<Box<dyn Hook>> {
    let made = |event| -> Box<dyn Hook> {
        Box::new(Acts {
            trail: Arc::clone(trail),
            event,
        })
    };
    EVENTS.into_iter().map(made).collect()
}

type Act<'a> = (&'static str, Vec<(&'static str, &'a str)>);

pub(super) fn act<'a>(event: &Event<'a>) -> Option<Act<'a>> {
    Some(match event {
        Event::SessionStart { resumed: true } => ("session resume", Vec::new()),
        Event::SessionStart { resumed: false } => ("session start", Vec::new()),
        Event::SessionEnd => ("session end", Vec::new()),
        Event::PostToolUse { past, .. } => {
            let did = if past.ok { "tool" } else { "tool failed" };
            (did, vec![("tool", past.tool.as_str())])
        }
        Event::SubagentStart { agent, .. } => ("agent start", vec![("agent", agent)]),
        Event::Compact { .. } => ("conversation compact", Vec::new()),
        Event::ConversationRewritten { by, .. } => ("conversation rewrite", vec![("cause", by)]),
        Event::FolderAdded { folder } => ("folder add", vec![("folder", folder)]),
        _ => return None,
    })
}

impl Hook for Acts {
    fn name(&self) -> &str {
        "audit"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        if let Some((did, mut fields)) = act(event) {
            self.trail.opened(ctx.session);
            if !ctx.main {
                fields.push(("thread", ctx.thread));
            }
            if let Event::PostToolUse { past, .. } = event
                && self.trail.within(past)
            {
                fields.push(("allowed", CONTAINER));
            }
            fields.push(("trace", ctx.span.trace));
            fields.push(("span", ctx.span.id));
            self.trail.note(did, &fields);
        }
        Ok(HookResult::default())
    }
}

use super::machine::{UNATTENDED, personal};
use crate::trail::Trail;
use access::Principal;
use remote::audit::By;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::Arc;

const REFUSED: &str = "The browser belongs to the person whose session this is, and only their own messages may use it. Go on without the browser, or ask them to send the message themselves.";

struct Guest {
    trail: Arc<Trail>,
    whose: String,
    tools: Vec<&'static str>,
}

fn whose() -> String {
    personal().map_or_else(|| Principal::owner().id, |person| person.id)
}

pub fn visiting(trail: &Arc<Trail>) -> Box<dyn Fn() -> bool + Send + Sync> {
    let (trail, whose) = (Arc::clone(trail), whose());
    Box::new(move || refused(&whose, &trail.by()).is_some())
}

pub fn hook(trail: &Arc<Trail>) -> Box<dyn Hook> {
    Box::new(Guest {
        trail: Arc::clone(trail),
        whose: whose(),
        tools: browser::tools(None)
            .iter()
            .map(|tool| tool.name())
            .collect(),
    })
}

fn refused(whose: &str, by: &By) -> Option<&'static str> {
    let own = by.who.id == whose || UNATTENDED.contains(&by.via);
    (!own).then_some(REFUSED)
}

impl Hook for Guest {
    fn name(&self) -> &str {
        "browser guest"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(self.tools.clone())
    }

    fn run(&self, _ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        let refused = refused(&self.whose, &self.trail.by());
        let refused = refused.filter(|_| !browser::relayed::offered());
        Ok(HookResult {
            block: refused.map(str::to_string),
            ..HookResult::default()
        })
    }
}

#[cfg(test)]
mod tests;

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

pub fn hook(trail: &Arc<Trail>) -> Box<dyn Hook> {
    let owner = || Principal::owner().id;
    Box::new(Guest {
        trail: Arc::clone(trail),
        whose: personal().map_or_else(owner, |person| person.id),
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
        Ok(HookResult {
            block: refused(&self.whose, &self.trail.by()).map(str::to_string),
            ..HookResult::default()
        })
    }
}

const ALONE: &str = "The computer is only driven while the person asks: nothing that starts by itself may use it. Go on without the computer.";

struct Unattended(Arc<Trail>);

pub fn unattended(trail: &Arc<Trail>) -> Box<dyn Hook> {
    Box::new(Unattended(Arc::clone(trail)))
}

fn alone(by: &By) -> Option<&'static str> {
    UNATTENDED.contains(&by.via).then_some(ALONE)
}

impl Hook for Unattended {
    fn name(&self) -> &str {
        "computer unattended"
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn tools(&self) -> Option<Vec<&str>> {
        Some(computer::NAMES.to_vec())
    }

    fn run(&self, _ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        Ok(HookResult {
            block: alone(&self.0.by()).map(str::to_string),
            ..HookResult::default()
        })
    }
}

#[cfg(test)]
mod tests;

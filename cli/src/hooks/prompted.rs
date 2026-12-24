use crate::prompts::DELEGATED;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update};

struct Delegated;

pub fn prompted() -> Box<dyn Hook> {
    Box::new(Delegated)
}

impl Hook for Delegated {
    fn name(&self) -> &str {
        "delegated"
    }

    fn event(&self) -> &str {
        "SystemPrompt"
    }

    fn agents(&self) -> Agents {
        Agents::Subagents
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::SystemPrompt { system, .. } = event else {
            return Ok(HookResult::default());
        };
        let told = format!("{system}\n\n{DELEGATED}");
        Ok(HookResult::update(Update::System(told)))
    }
}

#[cfg(test)]
mod tests;

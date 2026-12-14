use crate::prompts::continued;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Update};

struct Continued;

pub fn hook() -> Box<dyn Hook> {
    Box::new(Continued)
}

impl Hook for Continued {
    fn name(&self) -> &str {
        "continued"
    }

    fn event(&self) -> &str {
        "SubagentStop"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        match event {
            Event::SubagentStop {
                ok: true,
                kept: true,
                thread,
                report,
                ..
            } => Ok(HookResult::update(Update::Report(continued(
                report, thread,
            )))),
            _ => Ok(HookResult::default()),
        }
    }
}

#[cfg(test)]
mod tests;

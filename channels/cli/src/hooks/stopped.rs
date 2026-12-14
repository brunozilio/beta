use crate::prompts::STOPPED;
use sdk::hook::{Event, Hook, HookCtx, HookResult, Update};

struct Stopped;

pub fn hook() -> Box<dyn Hook> {
    Box::new(Stopped)
}

impl Hook for Stopped {
    fn name(&self) -> &str {
        "stopped"
    }

    fn event(&self) -> &str {
        "SubagentStop"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        match event {
            Event::SubagentStop {
                stopped: true,
                report,
                ..
            } => Ok(HookResult::update(Update::Report(format!(
                "{STOPPED}{report}"
            )))),
            _ => Ok(HookResult::default()),
        }
    }
}

#[cfg(test)]
mod tests;

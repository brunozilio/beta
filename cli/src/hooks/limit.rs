use sdk::hook::{Event, Hook, HookCtx, HookResult};

pub const MAX_CALLS: usize = 100;

pub const TURNS: &str = "The work stopped here: this message used as many model turns as one message may, without a final answer. Send a message to carry on, or narrow the task.";

struct Limit;

pub fn hook() -> Box<dyn Hook> {
    Box::new(Limit)
}

impl Hook for Limit {
    fn name(&self) -> &str {
        "call_limit"
    }

    fn event(&self) -> &str {
        "PreModelCall"
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        match event {
            Event::PreModelCall { calls } if *calls >= MAX_CALLS => Ok(HookResult::block(TURNS)),
            _ => Ok(HookResult::default()),
        }
    }
}

#[cfg(test)]
mod tests;

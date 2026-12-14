use crate::prompts::{BACKGROUND, DELEGATED};
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Update};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const BACKGROUNDED: &str = "Backgrounded";

struct Delegated;

struct Background {
    on: Arc<AtomicBool>,
}

struct Backgrounded {
    on: Arc<AtomicBool>,
}

pub fn prompted() -> Vec<Box<dyn Hook>> {
    let on = Arc::new(AtomicBool::new(false));
    vec![
        Box::new(Backgrounded {
            on: Arc::clone(&on),
        }),
        Box::new(Background { on }),
        Box::new(Delegated),
    ]
}

pub fn backgrounded() -> Event<'static> {
    Event::Custom {
        name: BACKGROUNDED,
        input: &json::Value::Null,
    }
}

fn appended(event: &Event, text: &str) -> HookResult {
    let Event::SystemPrompt { system, .. } = event else {
        return HookResult::default();
    };
    HookResult::update(Update::System(format!("{system}\n\n{text}")))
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
        Ok(appended(event, DELEGATED))
    }
}

impl Hook for Background {
    fn name(&self) -> &str {
        "background_session"
    }

    fn event(&self) -> &str {
        "SystemPrompt"
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        match self.on.load(Ordering::SeqCst) {
            true => Ok(appended(event, BACKGROUND)),
            false => Ok(HookResult::default()),
        }
    }
}

impl Hook for Backgrounded {
    fn name(&self) -> &str {
        "background_session"
    }

    fn event(&self) -> &str {
        BACKGROUNDED
    }

    fn run(&self, _ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        self.on.store(true, Ordering::SeqCst);
        Ok(HookResult::default())
    }
}

#[cfg(test)]
mod tests;

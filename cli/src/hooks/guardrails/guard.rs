use super::spelled::plain;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use sdk::{Attempt, Past};
use std::sync::Arc;

pub const BEFORE: &str = "PreToolUse";

type Check<T> = fn(&T, &Attempt, &[Past]) -> Result<(), String>;
type Confirm<T> = fn(&T, &Attempt) -> Option<String>;

pub struct Guard<T> {
    name: &'static str,
    state: Arc<T>,
    check: Option<Check<T>>,
    confirm: Option<Confirm<T>>,
}

impl<T: Send + Sync + 'static> Guard<T> {
    pub fn checking(name: &'static str, state: Arc<T>, check: Check<T>) -> Box<dyn Hook> {
        Box::new(Guard {
            name,
            state,
            check: Some(check),
            confirm: None,
        })
    }

    pub fn asking(name: &'static str, state: Arc<T>, confirm: Confirm<T>) -> Box<dyn Hook> {
        Box::new(Guard {
            name,
            state,
            check: None,
            confirm: Some(confirm),
        })
    }
}

impl<T: Send + Sync> Hook for Guard<T> {
    fn name(&self) -> &str {
        self.name
    }

    fn event(&self) -> &str {
        BEFORE
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, past } = event else {
            return Ok(HookResult::default());
        };
        let checked = self
            .check
            .map_or(Ok(()), |check| check(&self.state, attempt, past));
        if let Err(reason) = checked {
            let name = self.name;
            return Ok(HookResult::block(format!(
                "blocked by the {name} guardrail: {}",
                plain(&reason)
            )));
        }
        let asked = self
            .confirm
            .and_then(|confirm| confirm(&self.state, attempt));
        Ok(HookResult {
            confirm: asked.map(|reason| {
                let reason = plain(&reason);
                format!("the {} guardrail asks: {reason}", self.name)
            }),
            ..HookResult::default()
        })
    }
}

#[cfg(test)]
mod tests;

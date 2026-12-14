use super::JUDGES;
use crate::hooks::guardrails::BEFORE;
use sdk::Decision;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, Default)]
pub struct Current(Arc<Mutex<Option<Arc<AtomicUsize>>>>);

impl Current {
    pub fn follow(&self, at: Arc<AtomicUsize>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(at);
    }

    fn at(&self) -> usize {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.as_ref().map_or(0, |at| at.load(Ordering::SeqCst))
    }
}

struct Judge {
    current: Current,
}

pub fn judge(current: &Current) -> Box<dyn Hook> {
    Box::new(Judge {
        current: current.clone(),
    })
}

impl Hook for Judge {
    fn name(&self) -> &str {
        "mode"
    }

    fn event(&self) -> &str {
        BEFORE
    }

    fn run(&self, _ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        let judged = JUDGES[self.current.at() % JUDGES.len()];
        Ok(match judged(attempt) {
            Decision::Allow => HookResult {
                allow: true,
                ..HookResult::default()
            },
            Decision::Deny(reason) => HookResult::block(reason),
            Decision::Ask | Decision::Confirm(_) => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;

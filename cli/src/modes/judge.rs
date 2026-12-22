use super::always::Always;
use super::contained::Contained;
use super::{JUDGES, KEY, all};
use crate::hooks::guardrails::BEFORE;
use json::Value;
use sdk::Decision;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

#[derive(Clone, Default)]
pub struct Current(Arc<AtomicUsize>, Always, Contained);

impl Current {
    pub fn index(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.0)
    }

    pub fn always(&self) -> Always {
        self.1.clone()
    }

    pub fn contained(&self) -> Contained {
        self.2.clone()
    }

    pub fn at(&self) -> usize {
        self.0.load(Ordering::SeqCst) % JUDGES.len()
    }

    pub fn set(&self, at: usize) {
        self.0.store(at % JUDGES.len(), Ordering::SeqCst);
    }

    pub fn name(&self) -> &'static str {
        all().get(self.at()).map_or("", |mode| mode.name())
    }

    pub fn take(&self, metadata: &Value) {
        let named = metadata.get(KEY).and_then(Value::as_str);
        if let Some(at) = named.and_then(|name| super::named(name).ok()) {
            self.set(at);
        }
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

pub(super) fn noted(ctx: &HookCtx, name: &str) {
    let mut metadata = ctx.metadata.lock().unwrap_or_else(PoisonError::into_inner);
    let mut fields = match &*metadata {
        Value::Object(fields) => fields.clone(),
        _ => Vec::new(),
    };
    fields.retain(|(key, _)| key != KEY);
    fields.push((KEY.to_string(), Value::String(name.to_string())));
    *metadata = Value::Object(fields);
}

impl Hook for Judge {
    fn name(&self) -> &str {
        "mode"
    }

    fn event(&self) -> &str {
        BEFORE
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::PreToolUse { attempt, .. } = event else {
            return Ok(HookResult::default());
        };
        if ctx.main {
            noted(ctx, self.current.name());
        }
        let always = &self.current.1;
        if ctx.main {
            always.within(self.current.at());
        }
        if self.current.2.freezes(self.current.name(), attempt) {
            return Ok(HookResult {
                allow: true,
                ..HookResult::default()
            });
        }
        let judged = JUDGES[self.current.at()];
        Ok(match judged(attempt) {
            Decision::Allow => HookResult {
                allow: true,
                ..HookResult::default()
            },
            Decision::Deny(reason) => HookResult::block(reason),
            Decision::Ask if self.current.2.allows(self.current.name(), attempt) => HookResult {
                allow: true,
                ..HookResult::default()
            },
            Decision::Ask if ctx.main && always.holds(attempt) => HookResult {
                allow: true,
                ..HookResult::default()
            },
            Decision::Ask if ctx.main => {
                always.asked(attempt);
                HookResult::default()
            }
            Decision::Ask | Decision::Confirm(_) => HookResult::default(),
        })
    }
}

#[cfg(test)]
mod tests;

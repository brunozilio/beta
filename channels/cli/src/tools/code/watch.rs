use super::Runners;
use sdk::{Past, Reminder, ToolCtx};
use std::sync::TryLockError;

const MAIN: &str = "main";
const CALLS: &str = "A background script is waiting to make tool calls: call REPL (any code, such as `null`) so they run.";

pub struct Background {
    pub(super) runners: Runners,
}

impl Background {
    fn heard(&self, ctx: &ToolCtx, take: bool) -> Option<String> {
        let shared = self.runners.of(MAIN);
        let mut runner = match shared.try_lock() {
            Ok(runner) => runner,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        runner.listen(ctx.clock.now_ms());
        if !take {
            return runner.waiting().then(String::new);
        }
        let mut said = std::mem::take(&mut runner.finished);
        if !runner.inbox.is_empty() {
            said.push(CALLS.to_string());
        }
        (!said.is_empty()).then(|| said.join("\n\n"))
    }
}

impl Reminder for Background {
    fn name(&self) -> &'static str {
        "repl"
    }

    fn message(&self, ctx: &ToolCtx, _first: bool) -> Option<String> {
        self.heard(ctx, true)
    }

    fn after(&self, _ctx: &ToolCtx, _past: &Past, _main: bool) -> Option<String> {
        None
    }

    fn waiting(&self, ctx: &ToolCtx) -> bool {
        self.heard(ctx, false).is_some()
    }
}

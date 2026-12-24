use json::Value;
use sdk::hook::{Event, Hook, HookCtx, HookResult};
use std::sync::OnceLock;

pub const KEY: &str = "answer_after";

pub const ANSWER: &str = "The time to look into this is over, so no more tools run. Give your final answer now, in the format asked for, with what you have already verified, and leave out what you could not check.";

struct Timely {
    longest_ms: i64,
    began: OnceLock<i64>,
}

pub fn hook(config: &Value) -> Option<Box<dyn Hook>> {
    let seconds = config.get(KEY)?.as_f64().filter(|seconds| *seconds > 0.0)?;
    Some(Box::new(Timely {
        longest_ms: (seconds * 1000.0) as i64,
        began: OnceLock::new(),
    }))
}

impl Hook for Timely {
    fn name(&self) -> &str {
        KEY
    }

    fn event(&self) -> &str {
        "PreToolUse"
    }

    fn run(&self, ctx: &HookCtx, _event: &Event) -> Result<HookResult, String> {
        let now = ctx.tools.clock.now_ms();
        let began = *self.began.get_or_init(|| now);
        if now.saturating_sub(began) < self.longest_ms {
            return Ok(HookResult::default());
        }
        Ok(HookResult::block(ANSWER))
    }
}

#[cfg(test)]
mod tests;

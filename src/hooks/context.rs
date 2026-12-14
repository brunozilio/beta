mod mask;

use super::compaction::{compacted, full};
use mask::Plan;
use sdk::hook::{Agents, Event, Hook, HookCtx, HookResult, Replace, Room};
use sdk::{Message, Show};

const LIMIT_SHARE: u64 = 90;
const MASK_SHARE: u64 = 50;
const GAIN_SHARE: u64 = 10;

pub const MASKED: &str =
    "Older tool outputs were hidden to save room; the calls and the answers stay.";

pub const HIDDEN: &str = "hidden to save room; run the call again if you need it";

struct Context;

pub fn hook() -> Box<dyn Hook> {
    Box::new(Context)
}

pub fn limit(window: u64, compact_at: Option<u64>) -> u64 {
    match window {
        0 => u64::MAX,
        _ => compact_at.unwrap_or(window * LIMIT_SHARE / 100),
    }
}

fn masked(messages: &mut [Message], room: &Room, limit: u64) -> u64 {
    let plan = Plan {
        used: room.used,
        from: limit / 100 * MASK_SHARE,
        gain: limit / 100 * GAIN_SHARE,
        hidden: HIDDEN,
    };
    mask::mask(messages, &plan)
}

impl Hook for Context {
    fn name(&self) -> &str {
        "context"
    }

    fn event(&self) -> &str {
        "UserPromptSubmit"
    }

    fn agents(&self) -> Agents {
        Agents::Main
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let Event::UserPromptSubmit { room, .. } = event else {
            return Ok(HookResult::default());
        };
        let limit = limit(room.window, room.compact_at);
        let before = ctx.core.messages();
        let mut messages = before.clone();
        let freed = masked(&mut messages, room, limit);
        if freed > 0 {
            ctx.tools.front.show(&Show::Note(MASKED));
        }
        let mut answer = HookResult::default();
        if room.used.saturating_sub(freed) >= limit {
            answer = compacted(ctx, &messages, &full(room.window));
            if let Some(replace) = answer.messages.take() {
                replace.applied(&mut messages)?;
            }
        }
        if messages != before {
            answer.messages = Some(Replace {
                from: 0,
                to: None,
                with: messages,
            });
        }
        Ok(answer)
    }
}

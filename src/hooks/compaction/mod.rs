mod shrink;
mod summary;
mod transcript;

use crate::prompts::{CONTINUES, FULL, OVERFLOWED, SUMMARIZER};
use sdk::hook::{Event, Hook, HookCtx, HookResult, Llm, Prefix, Replace};
use sdk::{Block, Message, Role};
use shrink::{Plan, summarized};

const LABEL: &str = "compact";
const BUDGET_SHARE: u64 = 75;
const KEEP_DIVISOR: u64 = 4;

struct Compaction {
    event: &'static str,
}

pub fn hooks() -> Vec<Box<dyn Hook>> {
    ["ContextFull", "Compact"]
        .into_iter()
        .map(|event| Box::new(Compaction { event }) as Box<dyn Hook>)
        .collect()
}

impl Hook for Compaction {
    fn name(&self) -> &str {
        "compaction"
    }

    fn event(&self) -> &str {
        self.event
    }

    fn run(&self, ctx: &HookCtx, event: &Event) -> Result<HookResult, String> {
        let (window, focus, shared, done) = match *event {
            Event::ContextFull {
                window, refused, ..
            } => (
                window,
                None,
                !refused,
                Some(if refused { OVERFLOWED } else { FULL }),
            ),
            Event::Compact { focus, window } => (window, Some(focus), true, None),
            _ => return Ok(HookResult::default()),
        };
        let plan = Plan {
            keep: if done.is_some() {
                window / KEEP_DIVISOR
            } else {
                0
            },
            budget: window * BUDGET_SHARE / 100,
            focus,
            shared,
            cancelled: &|| ctx.cancelled(),
        };
        let messages = ctx.core.messages();
        let asked = summarized(&messages, &plan, &mut |older, text| ask(ctx, older, text));
        Ok(match (asked, done) {
            (Ok(Some((cut, summary))), done) => HookResult {
                messages: Some(replaced(cut, &summary)),
                show: done.map(str::to_string),
                ..HookResult::default()
            },
            (Ok(None), _) => HookResult::default(),
            (Err(problem), Some(_)) => HookResult {
                show: Some(format!("Compaction skipped: {problem}")),
                ..HookResult::default()
            },
            (Err(problem), None) => HookResult::block(problem),
        })
    }
}

fn replaced(cut: usize, summary: &str) -> Replace {
    let continues = Message {
        role: Role::User,
        blocks: vec![Block::Reminder(format!("{CONTINUES}\n\n{summary}"))],
    };
    Replace {
        from: 0,
        to: Some(cut),
        with: vec![continues],
    }
}

fn ask(ctx: &HookCtx, older: &[Message], text: &str) -> Result<String, String> {
    let request = if older.is_empty() {
        Llm {
            label: LABEL,
            system: Some(SUMMARIZER),
            messages: vec![transcript::user(Block::Text(text.to_string()))],
            ..Llm::default()
        }
    } else {
        Llm {
            label: LABEL,
            prefix: Prefix::Main,
            messages: transcript::asking(older, text),
            ..Llm::default()
        }
    };
    ctx.core.llm(request)
}

#[cfg(test)]
mod tests;

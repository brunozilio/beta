use super::held;
use super::hooked::{Group, PROMPT, Reminded, START, context};
use sdk::ToolCtx;
use std::sync::Mutex;

const EVERY: usize = 40;

const CHECK: &str = "This note comes from the harness, to prompt a short check before you go on; it is not a finding about this session.

The longer a session runs, the more each step is shaped by the steps before it. A small assumption accepted early can quietly become the ground everything else stands on.

Before you go on, check: is what you are doing still what the person asked for, and is it still inside the spec of the task? Did each claim you made come from something you ran or read, rather than from what you expected? Is anything you said is done actually verified?

Let the check change your next step only as much as it should, which may be not at all. Do not mention this note to the person.";

#[derive(Default)]
pub struct Long {
    turns: Mutex<usize>,
}

impl Long {
    pub(super) fn reminded(self) -> Reminded {
        Group::new("long", self)
            .on(START, |me, _, _| {
                me.begin();
                None
            })
            .main(PROMPT, |me, ctx, _| context(me.message(ctx.tools, false)))
            .done()
    }

    fn begin(&self) {
        *held(&self.turns) = 0;
    }

    fn message(&self, _ctx: &ToolCtx, _first: bool) -> Option<String> {
        let mut turns = held(&self.turns);
        *turns += 1;
        turns.is_multiple_of(EVERY).then(|| CHECK.to_string())
    }
}

#[cfg(test)]
mod tests;

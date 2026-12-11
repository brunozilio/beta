use super::held;
use sdk::{Reminder, ToolCtx};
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

impl Reminder for Long {
    fn name(&self) -> &'static str {
        "long"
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
mod tests {
    use super::Long;
    use crate::hooks::reminders::testing::Bed;
    use sdk::Reminder;

    #[test]
    fn a_long_session_gets_the_check_every_forty_messages() {
        let bed = Bed::default();
        let long = Long::default();
        let checks = (0..80)
            .filter_map(|_| long.message(&bed.ctx(), false))
            .count();
        assert_eq!(checks, 2);
        long.begin();
        assert!((0..39).all(|_| long.message(&bed.ctx(), false).is_none()));
    }
}

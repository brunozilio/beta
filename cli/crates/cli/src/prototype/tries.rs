use std::time::Duration;

const FAILURES: u32 = 3;
pub const LONGEST: Duration = Duration::from_secs(10 * 60);
const AGAIN: &str = "Fix it in the copy or in the commands and call show again.";
pub const GIVE_UP: &str =
    "Stop here and do not try the prototype again: call DrawScreen with the same decisions.";

#[derive(Default)]
pub struct Tries {
    failures: u32,
    spent: Duration,
}

impl Tries {
    pub fn left(&self) -> Option<Duration> {
        let left = LONGEST.checked_sub(self.spent)?;
        (self.failures < FAILURES && !left.is_zero()).then_some(left)
    }

    pub fn shown(&mut self) {
        *self = Tries::default();
    }

    pub fn failed(&mut self, why: &str, took: Duration) -> String {
        self.failures += 1;
        self.spent += took;
        let next = if self.left().is_some() {
            AGAIN
        } else {
            GIVE_UP
        };
        format!("{why}\n\n{next}")
    }
}

#[cfg(test)]
mod tests;

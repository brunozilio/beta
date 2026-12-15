mod codec;
mod duration;

pub use duration::duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Retry {
    pub max_attempts: u32,
    pub initial: u64,
    pub factor: f64,
    pub max: u64,
    pub jitter: f64,
}

impl Default for Retry {
    fn default() -> Self {
        Retry {
            max_attempts: 1,
            initial: 1_000,
            factor: 2.0,
            max: 60_000,
            jitter: 0.0,
        }
    }
}

impl Retry {
    pub fn allows(&self, failed: u32) -> bool {
        failed < self.max_attempts
    }

    pub fn delay(&self, failed: u32, draw: f64) -> u64 {
        let exponent = i32::try_from(failed.saturating_sub(1)).unwrap_or(i32::MAX);
        let ceiling = self.max as f64;
        let grown = (self.initial as f64 * self.factor.powi(exponent)).min(ceiling);
        let draw = if draw.is_finite() {
            draw.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let spread = 1.0 - self.jitter + 2.0 * self.jitter * draw;
        (grown * spread).clamp(0.0, ceiling).round() as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breaker {
    pub key: String,
    pub failures: u32,
    pub cooldown: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    pub failures: u32,
    pub opened: Option<i64>,
}

impl Breaker {
    pub fn admits(&self, tally: &Tally, now: i64) -> bool {
        match tally.opened {
            None => true,
            Some(opened) => now >= opened.saturating_add_unsigned(self.cooldown),
        }
    }

    pub fn after(&self, tally: &Tally, succeeded: bool, now: i64) -> Tally {
        if succeeded {
            return Tally::default();
        }
        let failures = tally.failures.saturating_add(1);
        let opened = if failures >= self.failures {
            Some(now)
        } else {
            tally.opened
        };
        Tally { failures, opened }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Policy {
    pub retry: Retry,
    pub start_to_close: Option<u64>,
    pub schedule_to_close: Option<u64>,
    pub breaker: Option<Breaker>,
}

#[cfg(test)]
mod tests;

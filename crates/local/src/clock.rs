use sdk::ports;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub struct Clock;

impl ports::Clock for Clock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as i64)
    }

    fn sleep(&self, seconds: u64) {
        thread::sleep(Duration::from_secs(seconds));
    }
}

#[cfg(test)]
mod tests;

use json::Value;
use sdk::{Reading, Reminder, ToolCtx};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

const SWITCH: &str = "meter";
const MINUTE_MS: u64 = 60_000;
const CALLS_STEP: u64 = 10;
const SPENT_MARKS: [f64; 6] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0];
const MINUTE_MARKS: [u64; 4] = [5, 15, 30, 60];
const ABOUT: &str = "When a round of tool results crosses a mark, the last result ends with a line from the harness that starts with [{name}]. The marks are every 10 model calls in this turn, each quarter of the model's context window, a session cost of 1, 2, 5, 10, 20 or 50, and 5, 15, 30 or 60 minutes since the person's message. The line gives the number of model calls in this turn, the tokens the last call sent against the context window when it is known, the tokens sent (and read from cache) and received in the whole session including helper agents, its cost so far, and the time since the person's message.";

#[derive(Default, Clone, Copy)]
struct Marks {
    calls: u64,
    context: u64,
    spent: usize,
    minutes: usize,
}

pub struct Meter {
    on: AtomicBool,
    passed: Mutex<(u64, Marks)>,
}

impl Default for Meter {
    fn default() -> Self {
        Meter {
            on: AtomicBool::new(true),
            passed: Mutex::new((0, Marks::default())),
        }
    }
}

impl Meter {
    fn crossed(&self, reading: &Reading) -> bool {
        let mut passed = self.passed.lock().unwrap_or_else(PoisonError::into_inner);
        let (turn, before) = *passed;
        let mut before = before;
        if reading.turn < turn {
            before.calls = 0;
            before.minutes = 0;
        }
        let now = marks(reading);
        let crossed = now.calls > before.calls
            || now.context > before.context
            || now.spent > before.spent
            || now.minutes > before.minutes;
        *passed = (
            reading.turn,
            Marks {
                calls: now.calls.max(before.calls),
                context: now.context.max(before.context),
                spent: now.spent.max(before.spent),
                minutes: now.minutes.max(before.minutes),
            },
        );
        crossed
    }
}

fn marks(reading: &Reading) -> Marks {
    let spent = reading.credits.or(reading.cost).unwrap_or_default();
    Marks {
        calls: reading.turn / CALLS_STEP,
        context: reading
            .window
            .filter(|window| *window > 0)
            .map_or(0, |window| (reading.context * 4 / window).min(3)),
        spent: SPENT_MARKS.iter().filter(|mark| spent >= **mark).count(),
        minutes: MINUTE_MARKS
            .iter()
            .filter(|mark| reading.elapsed_ms >= **mark * MINUTE_MS)
            .count(),
    }
}

impl Reminder for Meter {
    fn name(&self) -> &'static str {
        SWITCH
    }

    fn configure(&self, config: &Value) {
        let on = !matches!(config.get(SWITCH), Some(Value::Bool(false)));
        self.on.store(on, Ordering::SeqCst);
    }

    fn system(&self, _ctx: &ToolCtx, main: bool) -> Option<String> {
        let on = main && self.on.load(Ordering::SeqCst);
        on.then(|| sys::brand::fill(ABOUT))
    }

    fn stepped(&self, reading: &Reading) -> Option<String> {
        let on = self.on.load(Ordering::SeqCst) && self.crossed(reading);
        on.then(|| line(reading))
    }
}

pub fn line(reading: &Reading) -> String {
    let window = reading
        .window
        .map(|window| format!(" / {}", grouped(window)))
        .unwrap_or_default();
    let mut parts = vec![
        format!("[{}] turn {}", sys::brand::name(), reading.turn),
        format!("context {}{window} tokens", grouped(reading.context)),
        format!(
            "total in {} (cached {}) out {}",
            grouped(reading.input),
            grouped(reading.cached),
            grouped(reading.output)
        ),
    ];
    parts.extend(spent(reading));
    parts.push(elapsed(reading.elapsed_ms));
    parts.join(" | ")
}

fn spent(reading: &Reading) -> Option<String> {
    match (reading.cost, reading.credits) {
        (_, Some(credits)) => Some(format!("{credits:.2} credits")),
        (Some(cost), None) => Some(format!("${cost:.2}")),
        (None, None) => None,
    }
}

fn elapsed(ms: u64) -> String {
    if ms < MINUTE_MS {
        return format!("{} s elapsed", ms / 1000);
    }
    format!("{:.1} min elapsed", ms as f64 / MINUTE_MS as f64)
}

fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests;

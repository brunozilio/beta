use json::Value;
use sdk::{Reading, Reminder, ToolCtx};
use std::sync::atomic::{AtomicBool, Ordering};

const SWITCH: &str = "meter";
const MINUTE_MS: u64 = 60_000;
const ABOUT: &str = "After each round of tool results, the last result ends with a line from the harness that starts with [{name}]: the number of model calls in this turn, the tokens the last call sent against the model's context window when it is known, the tokens sent (and read from cache) and received in the whole session including helper agents, its cost so far, and the time since the person's message.";

pub struct Meter {
    on: AtomicBool,
}

impl Default for Meter {
    fn default() -> Self {
        Meter {
            on: AtomicBool::new(true),
        }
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
        self.on.load(Ordering::SeqCst).then(|| line(reading))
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
mod tests {
    use super::{Meter, grouped, line};
    use crate::hooks::reminders::testing::Bed;
    use sdk::{Reading, Reminder};

    fn reading() -> Reading {
        Reading {
            turn: 7,
            context: 41_230,
            window: Some(200_000),
            input: 312_400,
            cached: 290_100,
            output: 9_800,
            cost: Some(0.8412),
            credits: None,
            elapsed_ms: 192_000,
        }
    }

    #[test]
    fn the_line_reads_turn_context_totals_cost_and_time() {
        assert_eq!(
            line(&reading()),
            sys::brand::fill(
                "[{name}] turn 7 | context 41,230 / 200,000 tokens | total in 312,400 (cached 290,100) out 9,800 | $0.84 | 3.2 min elapsed"
            )
        );
    }

    #[test]
    fn an_unknown_window_or_price_is_left_out_and_credits_replace_the_cost() {
        let unknown = Reading {
            window: None,
            cost: None,
            elapsed_ms: 45_900,
            ..reading()
        };
        let said = line(&unknown);
        assert!(said.contains("| context 41,230 tokens |"), "{said}");
        assert!(said.ends_with("out 9,800 | 45 s elapsed"), "{said}");
        let metered = Reading {
            credits: Some(1.5),
            ..reading()
        };
        assert!(line(&metered).contains("| 1.50 credits |"));
    }

    #[test]
    fn numbers_are_grouped_by_thousands() {
        let shown: Vec<String> = [0, 999, 1_000, 41_230, 1_234_567].map(grouped).to_vec();
        assert_eq!(shown, ["0", "999", "1,000", "41,230", "1,234,567"]);
    }

    #[test]
    fn it_speaks_unless_the_meter_is_turned_off_and_tells_only_the_main_agent_about_it() {
        let bed = Bed::default();
        let meter = Meter::default();
        assert!(meter.stepped(&reading()).is_some());
        meter.configure(&json::parse("{}").unwrap());
        assert!(meter.stepped(&reading()).is_some());
        let about = meter.system(&bed.ctx(), true).unwrap();
        assert!(about.contains(&format!("[{}]", sys::brand::name())));
        assert_eq!(meter.system(&bed.ctx(), false), None);
        meter.configure(&json::parse(r#"{"meter":false}"#).unwrap());
        assert_eq!(meter.stepped(&reading()), None);
        assert_eq!(meter.system(&bed.ctx(), true), None);
        meter.configure(&json::parse(r#"{"meter":true}"#).unwrap());
        assert!(meter.stepped(&reading()).is_some());
    }
}

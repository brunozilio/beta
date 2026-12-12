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
    fn it_speaks_only_when_a_mark_is_crossed_and_tells_only_the_main_agent_about_it() {
        let bed = Bed::default();
        let meter = Meter::default();
        assert_eq!(meter.stepped(&reading()), None);
        let tenth = Reading {
            turn: 10,
            ..reading()
        };
        assert!(meter.stepped(&tenth).is_some());
        assert_eq!(meter.stepped(&Reading { turn: 11, ..tenth }), None);
        let half = Reading {
            turn: 12,
            context: 100_000,
            ..reading()
        };
        assert!(meter.stepped(&half).is_some());
        assert_eq!(meter.stepped(&Reading { turn: 13, ..half }), None);
        let about = meter.system(&bed.ctx(), true).unwrap();
        assert!(about.contains(&format!("[{}]", sys::brand::name())));
        assert_eq!(meter.system(&bed.ctx(), false), None);
    }

    #[test]
    fn cost_and_time_marks_speak_once_and_a_new_turn_counts_calls_and_time_again() {
        let meter = Meter::default();
        let costly = Reading {
            cost: Some(1.2),
            ..reading()
        };
        assert!(meter.stepped(&costly).is_some());
        assert_eq!(meter.stepped(&Reading { turn: 8, ..costly }), None);
        let late = Reading {
            turn: 9,
            elapsed_ms: 5 * 60_000,
            ..costly
        };
        assert!(meter.stepped(&late).is_some());
        let next_turn = Reading {
            turn: 1,
            elapsed_ms: 1_000,
            ..costly
        };
        assert_eq!(meter.stepped(&next_turn), None);
        assert!(
            meter
                .stepped(&Reading {
                    turn: 10,
                    ..next_turn
                })
                .is_some()
        );
    }

    #[test]
    fn turned_off_it_never_speaks() {
        let bed = Bed::default();
        let meter = Meter::default();
        meter.configure(&json::parse(r#"{"meter":false}"#).unwrap());
        assert_eq!(
            meter.stepped(&Reading {
                turn: 10,
                ..reading()
            }),
            None
        );
        assert_eq!(meter.system(&bed.ctx(), true), None);
        meter.configure(&json::parse(r#"{"meter":true}"#).unwrap());
        assert!(
            meter
                .stepped(&Reading {
                    turn: 20,
                    ..reading()
                })
                .is_some()
        );
    }
}

use super::{Meter, grouped, line};
use crate::hooks::reminders::testing::Bed;
use sdk::Reading;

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
        toolbox::brand::fill(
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
    meter
        .settings
        .set(&json::parse(r#"{"meter":false}"#).unwrap());
    assert_eq!(
        meter.stepped(&Reading {
            turn: 10,
            ..reading()
        }),
        None
    );
    assert_eq!(meter.system(&bed.ctx(), true), None);
    meter
        .settings
        .set(&json::parse(r#"{"meter":true}"#).unwrap());
    assert!(
        meter
            .stepped(&Reading {
                turn: 20,
                ..reading()
            })
            .is_some()
    );
}

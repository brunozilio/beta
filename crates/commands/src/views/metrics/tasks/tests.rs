use super::lines;
use harness::metrics::{Metrics, Stop, Turn};

fn turn(stop: Stop, took: u64, cost: f64) -> Turn {
    Turn {
        stop,
        took,
        cost: Some(cost),
        planned: Some(1_000),
        ..Turn::default()
    }
}

#[test]
fn the_tasks_tab_shows_resolution_cost_time_and_why_each_stopped() {
    let metrics = Metrics {
        turns: vec![
            turn(Stop::Result, 60_000, 0.5),
            turn(Stop::Done, 30_000, 0.25),
            turn(Stop::Cancelled, 5_000, 0.25),
            turn(Stop::Limit, 600_000, 1.0),
        ],
        ..Metrics::default()
    };
    let shown = lines(&metrics).join("\n");
    assert!(shown.contains("50.0%  (2/4)"), "{shown}");
    assert!(shown.contains("$1.00"), "{shown}");
    assert!(shown.contains("median 45.0s"), "{shown}");
    assert!(shown.contains("interrupted by the person"), "{shown}");
    assert!(!shown.contains("provider error"), "{shown}");
}

#[test]
fn a_period_without_records_says_so() {
    let shown = lines(&Metrics::default()).join("\n");
    assert!(shown.contains("No task was recorded"));
}

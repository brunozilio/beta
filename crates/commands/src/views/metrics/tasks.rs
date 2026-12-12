use super::shown::{Row, dollars, none, rate, row, rows, spread};
use harness::metrics::{Metrics, Stop, Turn};
use sys::tr;

pub fn lines(metrics: &Metrics) -> Vec<String> {
    let turns = &metrics.turns;
    if turns.is_empty() {
        return vec![
            tr!("No task was recorded in this period.").to_string(),
            tr!("Each message is recorded as a task from this version on.").to_string(),
        ];
    }
    let total = turns.len() as u64;
    let resolved: Vec<&Turn> = turns.iter().filter(|turn| turn.stop.resolved()).collect();
    let took: Vec<u64> = resolved.iter().map(|turn| turn.took).collect();
    let planned: Vec<u64> = turns.iter().filter_map(|turn| turn.planned).collect();
    let mut table: Vec<Row> = vec![
        row(tr!("Tasks"), total.to_string()),
        row(tr!("Resolution rate"), rate(resolved.len() as u64, total)),
        row(
            tr!("Cost per resolved task"),
            per_resolved(turns, resolved.len()),
        ),
        row(tr!("Time to resolution"), spread(&took)),
        row(tr!("Planning time"), spread(&planned)),
        row(tr!("Stops"), String::new()),
    ];
    for stop in Stop::ALL {
        let count = turns.iter().filter(|turn| turn.stop == stop).count() as u64;
        if count > 0 {
            table.push((format!("  {}", said(stop)), rate(count, total)));
        }
    }
    rows(&table)
}

fn per_resolved(turns: &[Turn], resolved: usize) -> String {
    let cost: f64 = turns.iter().filter_map(|turn| turn.cost).sum();
    if resolved == 0 || cost == 0.0 {
        return none();
    }
    dollars(cost / resolved as f64)
}

fn said(stop: Stop) -> &'static str {
    match stop {
        Stop::Done => tr!("answered"),
        Stop::Result => tr!("result delivered"),
        Stop::Failed => tr!("failed"),
        Stop::Input => tr!("needs input"),
        Stop::Cancelled => tr!("interrupted by the person"),
        Stop::Limit => tr!("model call limit"),
        Stop::Error => tr!("provider error"),
    }
}

#[cfg(test)]
mod tests {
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
}

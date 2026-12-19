use super::shown::{Row, dollars, none, rate, row, rows, spread};
use builtin::metrics::{Metrics, Stop, Turn};
use words::tr;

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
mod tests;

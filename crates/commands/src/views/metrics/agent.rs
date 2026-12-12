use super::shown::{Row, counts, dollars, each, none, rate, row, rows};
use harness::Spent;
use harness::metrics::Metrics;
use sys::figures::format_tokens;
use sys::tr;

const TOP_TOOLS: usize = 3;

pub fn lines(metrics: &Metrics) -> Vec<String> {
    let seen = &metrics.seen;
    let spent = &metrics.spent;
    let blocked: u64 = seen.blocked.iter().map(|(_, count)| count).sum();
    let table: Vec<Row> = vec![
        row(tr!("Cache hit rate"), cache(spent)),
        row(tr!("Input tokens"), tokens(spent.prompt())),
        row(tr!("Reasoning tokens"), reasoning(metrics)),
        row(tr!("Output tokens"), tokens(spent.output)),
        row(tr!("Model calls"), spent.calls.to_string()),
        row(tr!("Estimated cost"), spent.cost.map_or_else(none, dollars)),
        row(tr!("Steps per task"), each(seen.steps, seen.turns)),
        row(tr!("Tool calls"), tool_calls(metrics)),
        row(tr!("By subagents"), by_helpers(metrics)),
        row(tr!("Most used"), counts(&seen.tools, TOP_TOOLS)),
        row(tr!("Tool error rate"), rate(seen.errors, seen.calls)),
        row(tr!("Violation rate"), rate(blocked, seen.calls)),
        row(tr!("Guardrails"), counts(&seen.blocked, TOP_TOOLS)),
        row(
            tr!("Human intervention rate"),
            rate(seen.intervened, seen.turns),
        ),
        row(tr!("Questions asked"), seen.asked.to_string()),
        row(tr!("Approvals asked"), approvals(metrics).to_string()),
        row(tr!("Calls declined"), seen.declined.to_string()),
        row(tr!("Calls interrupted"), seen.cancelled.to_string()),
        row(
            tr!("Compaction rate"),
            each(metrics.compactions, seen.turns),
        ),
        row(
            tr!("Memory write rate"),
            each(seen.memory_writes, seen.turns),
        ),
        row(tr!("Memory read rate"), each(seen.memory_reads, seen.turns)),
    ];
    rows(&table)
}

fn cache(spent: &Spent) -> String {
    if !spent.cached {
        return none();
    }
    rate(spent.cache_read, spent.prompt())
}

fn tokens(count: u64) -> String {
    format_tokens(count)
}

fn reasoning(metrics: &Metrics) -> String {
    tr!("~{} (estimated)", format_tokens(metrics.reasoning()))
}

fn tool_calls(metrics: &Metrics) -> String {
    let seen = &metrics.seen;
    format!("{} · {}", seen.calls, each(seen.calls, seen.turns))
}

fn by_helpers(metrics: &Metrics) -> String {
    rate(metrics.helpers.calls, metrics.seen.calls)
}

fn approvals(metrics: &Metrics) -> u64 {
    metrics.turns.iter().map(|turn| turn.asked).sum()
}

#[cfg(test)]
mod tests {
    use super::lines;
    use harness::Spent;
    use harness::metrics::{Metrics, Seen};

    #[test]
    fn the_agent_tab_shows_rates_over_the_tasks_and_calls_it_counted() {
        let metrics = Metrics {
            sessions: 2,
            spent: Spent {
                calls: 10,
                input: 100,
                cache_read: 900,
                output: 2_000,
                cached: true,
                cost: Some(1.5),
                ..Spent::default()
            },
            main_output: 2_000,
            compactions: 1,
            seen: Seen {
                turns: 4,
                steps: 10,
                calls: 20,
                errors: 2,
                tools: vec![("bash".to_string(), 12), ("read_file".to_string(), 8)],
                blocked: vec![("secrets".to_string(), 1)],
                intervened: 1,
                memory_writes: 2,
                visible: 500,
                ..Seen::default()
            },
            helpers: Seen {
                calls: 5,
                visible: 100,
                ..Seen::default()
            },
            turns: Vec::new(),
        };
        let shown = lines(&metrics).join("\n");
        assert!(shown.contains("90.0%  (900/1.0k)"), "{shown}");
        assert!(shown.contains("~1.6k (estimated)"), "{shown}");
        assert!(shown.contains("25.0%  (5/20)"), "{shown}");
        assert!(shown.contains("2.50 per task"), "{shown}");
        assert!(shown.contains("10.0%  (2/20)"), "{shown}");
        assert!(shown.contains("secrets 1"), "{shown}");
        assert!(shown.contains("25.0%  (1/4)"), "{shown}");
        assert!(shown.contains("$1.50"), "{shown}");
    }
}

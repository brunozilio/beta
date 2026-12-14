use super::shown::{Row, counts, dollars, each, none, rate, row, rows};
use builtin::metrics::Metrics;
use harness::Spent;
use toolbox::figures::format_tokens;
use words::tr;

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
mod tests;

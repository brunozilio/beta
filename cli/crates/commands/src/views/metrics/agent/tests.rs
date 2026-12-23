use super::lines;
use builtin::metrics::{Metrics, Seen};
use harness::Spent;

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
            tools: vec![("Bash".to_string(), 12), ("Read".to_string(), 8)],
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
        agents: Vec::new(),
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

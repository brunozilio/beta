use super::{Call, Spend, Spent, call_from, call_json};
use crate::Usage;

fn call(part: &str, usage: Usage, cost: Option<f64>) -> Call {
    Call {
        part: part.to_string(),
        model: "claude:claude-opus-5-5".to_string(),
        at: 1_700_000_000_000,
        took: 0,
        usage,
        cost,
        task: None,
    }
}

fn tokens(input: u64, output: u64, read: Option<u64>) -> Usage {
    Usage {
        input: Some(input),
        output: Some(output),
        cache_read: read,
        cache_write: read.map(|_| 0),
        ..Usage::default()
    }
}

#[test]
fn usage_adds_up_by_part_in_the_order_the_parts_first_spent() {
    let mut spend = Spend::default();
    spend.record(call("main", tokens(100, 10, Some(300)), Some(0.5)));
    spend.record(call("explore-1", tokens(50, 5, Some(0)), Some(0.25)));
    spend.record(call("main", tokens(100, 20, Some(700)), Some(0.25)));
    spend.record(call("title", tokens(10, 1, None), None));
    let parts = spend.parts();
    let named: Vec<&str> = parts.iter().map(|spent| spent.part.as_str()).collect();
    assert_eq!(named, vec!["main", "explore-1", "title"]);
    let main = &parts[0];
    assert_eq!((main.calls, main.input, main.output), (2, 200, 30));
    assert_eq!(
        (main.cache_read, main.hit_rate()),
        (1000, Some(1000.0 / 1200.0))
    );
    assert_eq!(main.cost, Some(0.75));
    assert_eq!((parts[2].hit_rate(), parts[2].cost), (None, None));
    let total = spend.total();
    assert_eq!((total.calls, total.prompt(), total.output), (4, 1260, 36));
    assert_eq!((total.cost, total.credits), (Some(1.0), None));
}

#[test]
fn the_context_is_what_the_last_call_of_the_part_sent() {
    let mut spend = Spend::default();
    assert_eq!(spend.context("main"), 0);
    spend.record(call("main", tokens(100, 10, Some(300)), None));
    spend.record(call("main", tokens(150, 20, Some(700)), None));
    spend.record(call("title", tokens(10, 1, None), None));
    assert_eq!(spend.context("main"), 850);
}

#[test]
fn calls_count_by_model_in_the_order_each_model_first_answered() {
    let mut spend = Spend::default();
    spend.record(call("main", tokens(100, 10, None), None));
    let mut small = call("title", tokens(10, 1, None), None);
    small.model = "claude:claude-haiku-5".to_string();
    spend.record(small);
    spend.record(call("main", tokens(100, 20, None), None));
    let models = spend.models();
    let counted: Vec<(&str, u64)> = models
        .iter()
        .map(|spent| (spent.part.as_str(), spent.calls))
        .collect();
    assert_eq!(
        counted,
        vec![("claude:claude-opus-5-5", 2), ("claude:claude-haiku-5", 1)]
    );
}

#[test]
fn credits_add_up_when_the_provider_meters_them() {
    let metered = |credits| Usage {
        credits: Some(credits),
        ..tokens(10, 1, None)
    };
    let spend = Spend::new(vec![
        call("main", metered(0.5), None),
        call("suggestion", metered(0.125), None),
    ]);
    assert_eq!(spend.total().credits, Some(0.625));
    assert_eq!(spend.total().hit_rate(), None);
}

#[test]
fn the_peak_is_the_largest_context_one_call_sent() {
    let spend = Spend::new(vec![
        call("main", tokens(100, 1, Some(300)), None),
        call("main", tokens(900, 1, None), None),
        call("main", tokens(200, 1, Some(500)), None),
    ]);
    assert_eq!(spend.total().peak, 900);
    assert_eq!(spend.total().prompt(), 2000);
}

#[test]
fn a_recorded_call_reads_back_as_it_was_written() {
    let mut usage = tokens(1200, 80, Some(4000));
    usage.credits = Some(0.0123);
    let written = call("explore-2", usage, Some(0.031));
    let line = call_json(&written).to_json();
    assert!(line.contains("\"part\":\"explore-2\""));
    assert_eq!(call_from(&json::parse(&line).unwrap()), written);
    let bare = call("main", Usage::default(), None);
    let line = call_json(&bare).to_json();
    assert!(!line.contains("input") && !line.contains("cost"));
    assert_eq!(call_from(&json::parse(&line).unwrap()), bare);
    let tagged = Call {
        task: Some("ABC-1".to_string()),
        ..bare
    };
    let line = call_json(&tagged).to_json();
    assert!(line.contains("\"task\":\"ABC-1\""));
    assert_eq!(call_from(&json::parse(&line).unwrap()), tagged);
}

#[test]
fn the_calls_after_a_mark_add_up_with_their_time() {
    let timed = |took: u64, output: u64| Call {
        took,
        ..call("main", tokens(100, output, None), Some(0.5))
    };
    let spend = Spend::new(vec![timed(900, 5), timed(1500, 40), timed(500, 10)]);
    assert_eq!(spend.count(), 3);
    let later = spend.since(1);
    assert_eq!((later.calls, later.output, later.took), (2, 50, 2000));
    assert_eq!(later.cost, Some(1.0));
    assert_eq!(spend.since(3), Spent::default());
    let line = call_json(&timed(1500, 40)).to_json();
    assert!(line.contains("\"took\":1500"));
    assert_eq!(call_from(&json::parse(&line).unwrap()).took, 1500);
}

#[test]
fn usage_adds_up_by_task_leaving_out_the_calls_of_no_task() {
    let on = |task: Option<&str>, cost: f64| Call {
        task: task.map(str::to_string),
        ..call("main", tokens(10, 1, None), Some(cost))
    };
    let spend = Spend::new(vec![
        on(None, 0.5),
        on(Some("ABC-1"), 0.25),
        on(Some("ABC-2"), 1.0),
        on(Some("ABC-1"), 0.25),
    ]);
    let tasks = spend.tasks();
    let named: Vec<(&str, u64, Option<f64>)> = tasks
        .iter()
        .map(|spent| (spent.part.as_str(), spent.calls, spent.cost))
        .collect();
    assert_eq!(
        named,
        vec![("ABC-1", 2, Some(0.5)), ("ABC-2", 1, Some(1.0))]
    );
    assert_eq!(spend.total().cost, Some(2.0));
}

#[test]
fn counts_too_large_to_add_stay_at_the_largest_instead_of_wrapping() {
    let resumed = call_from(&json::Value::Object(vec![
        ("part".to_string(), json::Value::String("main".to_string())),
        ("input".to_string(), json::Value::Number(f64::MAX)),
        ("cache_read".to_string(), json::Value::Number(f64::MAX)),
        ("took".to_string(), json::Value::Number(f64::MAX)),
    ]));
    assert_eq!(resumed.usage.input, Some(u64::MAX));
    let mut spend = Spend::new(vec![resumed.clone(), resumed]);
    spend.record(call("main", tokens(100, 10, Some(300)), None));
    let total = spend.total();
    assert_eq!((total.calls, total.input, total.output), (3, u64::MAX, 10));
    assert_eq!((total.peak, total.took), (u64::MAX, u64::MAX));
    assert_eq!(total.prompt(), u64::MAX);
    assert_eq!(
        Spend::new(spend.calls()[..1].to_vec()).context("main"),
        u64::MAX
    );
}

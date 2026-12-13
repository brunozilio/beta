use super::{drawn, parts, summary, title};
use crate::console::{Tone, Zone};
use harness::{Call, Spend, Spent};
use sdk::{Plan, Usage, Window};

#[test]
fn each_plan_window_is_a_title_a_bar_the_share_used_and_the_local_reset() {
    let window = |label: &str, used_percent: f64| Window {
        id: String::new(),
        label: label.to_string(),
        used_percent,
        resets_at: Some("2026-12-11T01:00:00.382Z".to_string()),
        starts_at: None,
    };
    let plan = Plan {
        plan: None,
        windows: vec![window("Week", 81.0), window("Week (Fable)", 99.1)],
    };
    let zone = Zone {
        name: "America/Sao_Paulo".to_string(),
        offset: -10_800,
    };
    let paint = |tone: Tone, text: &str| match tone {
        Tone::Accent => format!("[{}]", text.chars().count()),
        Tone::Dim => format!("<{text}>"),
        Tone::Bold => format!("*{text}*"),
    };
    let shown = drawn(&plan, &zone, &paint);
    let dim = "█".repeat(9);
    assert_eq!(shown[0], "*Current week (all models)*");
    assert_eq!(shown[1], format!("[41]<{dim}>  81% used"));
    assert_eq!(shown[2], "<Resets Dec 10 at 10pm (America/Sao_Paulo)>");
    assert_eq!(shown[3], "");
    assert_eq!(shown[4], "*Current week (Fable)*");
    assert_eq!(shown[5], "[50]<>  99% used");
    assert_eq!(title("Session (5 h)"), "Current session");
}

#[test]
fn a_summary_names_only_what_the_provider_reported() {
    let plain = Spent {
        calls: 1,
        input: 1500,
        output: 20,
        ..Spent::default()
    };
    assert_eq!(summary(&plain), "1 call · 1.5k in · 20 out");
    let full = Spent {
        calls: 3,
        input: 250,
        cache_read: 750,
        output: 40,
        cached: true,
        cost: Some(0.0123),
        ..Spent::default()
    };
    assert_eq!(
        summary(&full),
        "3 calls · 1.0k in · 40 out · 75% from cache · ~$0.0123"
    );
    let metered = Spent {
        calls: 48,
        input: 2_900_000,
        peak: 81_000,
        output: 12_000,
        credits: Some(3.1),
        ..Spent::default()
    };
    assert_eq!(
        summary(&metered),
        "48 calls · 3.100 credits · context up to 81.0k · 12.0k out"
    );
    assert_eq!(summary(&Spent::default()), "no calls yet");
}

#[test]
fn a_session_without_calls_says_so_in_one_line() {
    assert_eq!(parts(&Spend::default()), vec!["no calls yet"]);
}

#[test]
fn the_calls_made_on_a_task_add_up_under_its_id() {
    let call = |part: &str, task: Option<&str>| Call {
        part: part.to_string(),
        model: "kiro:claude-sonnet".to_string(),
        at: 0,
        took: 0,
        usage: Usage {
            credits: Some(0.5),
            ..Usage::default()
        },
        cost: None,
        task: task.map(str::to_string),
    };
    let spend = Spend::new(vec![
        call("main", None),
        call("main", Some("ABC-1")),
        call("implementer-1", Some("ABC-1")),
    ]);
    let lines = parts(&spend);
    let at = lines.iter().position(|line| line == "By task").unwrap();
    assert!(lines[at + 1].starts_with("ABC-1  2 calls"), "{lines:?}");
    assert!(lines[at + 1].contains("1.000 credits"), "{lines:?}");
    assert!(!parts(&Spend::new(vec![call("main", None)])).contains(&"By task".to_string()));
}

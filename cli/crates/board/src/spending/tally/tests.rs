use super::{Row, Tally, row as tied};
use crate::spending::filter::Filter;
use crate::spending::line::{Session, Sum};
use crate::spending::ties::{Tie, Ties};
use std::path::Path;

fn row(at: i64, tie: Tie, (who, account, model): (&str, &str, &str), cost: Option<f64>) -> Row {
    Row {
        at,
        tie,
        model: model.to_uppercase(),
        parts: [who, "pay", account, model].map(str::to_string),
        sum: Sum {
            calls: 1,
            unpriced: u64::from(cost.is_none()),
            tokens: 10.0,
            cost,
            credits: None,
            ..Sum::default()
        },
    }
}

fn rows() -> Vec<Row> {
    vec![
        row(1, Tie::Task(0), ("ana", "a", "opus"), Some(1.0)),
        row(11, Tie::Task(0), ("ana", "k", "opus"), Some(2.0)),
        row(12, Tie::Task(1), ("bia", "a", "mini"), None),
        row(13, Tie::Deleted, ("-", "a", "mini"), Some(4.0)),
    ]
}

#[test]
fn the_figures_follow_the_filters_and_a_menu_forgets_only_its_own() {
    let filter = Filter::asked("model=opus&since=10&edges=0,10,20").unwrap();
    let tally = Tally::of(&rows(), &filter);
    assert_eq!((tally.total.cost, tally.total.calls), (Some(2.0), 1));
    let models = &tally.parts[3];
    assert_eq!(models["opus"].cost, Some(2.0));
    assert_eq!(models["mini"].calls, 2);
    assert_eq!(tally.parts[0].len(), 1);
    assert_eq!(tally.bars[0]["a"].cost, Some(1.0));
    assert_eq!(tally.bars[1]["k"].cost, Some(2.0));
    assert_eq!(
        (tally.oldest, tally.names["opus"].as_str()),
        (Some(1), "OPUS")
    );
    assert_eq!(tally.series.len(), 2);
}

#[test]
fn what_belongs_to_no_task_is_told_apart_and_an_unknown_price_is_no_zero() {
    let tally = Tally::of(&rows(), &Filter::default());
    assert_eq!((tally.deleted.cost, tally.apart.calls), (Some(4.0), 0));
    assert_eq!((tally.tied.cost, tally.tied.unpriced), (Some(3.0), 1));
    assert_eq!(tally.tasks[&1].cost, None);
}

#[test]
fn asked_for_tasks_only_what_ran_outside_one_counts_nowhere() {
    let outside = row(2, Tie::Apart, ("ana", "z", "nano"), Some(8.0));
    let all: Vec<Row> = [vec![outside], rows()].into_iter().flatten().collect();
    let asked = |query: &str| Tally::of(&all, &Filter::asked(query).unwrap());
    let whole = asked("edges=0,10,20");
    assert_eq!((whole.total.cost, whole.apart.calls), (Some(15.0), 1));
    let tasks = asked("tasks=1&edges=0,10,20");
    assert_eq!((tasks.total.cost, tasks.apart.calls), (Some(7.0), 0));
    assert_eq!(tasks.deleted.cost, Some(4.0));
    assert!(!tasks.bars[0].contains_key("z"));
    assert!(!tasks.series.contains_key("z") && !tasks.parts[3].contains_key("nano"));
}

#[test]
fn an_account_is_its_provider_alone_whoever_owns_it() {
    let mut session = Session::default();
    for line in [
        r#"{"model":"claude:m","at":1000,"cost":1,"from":"own","by":"ana"}"#,
        r#"{"model":"claude:m","at":1000,"cost":2,"from":"server","by":"bia"}"#,
        r#"{"model":"claude:n","at":1000,"cost":4}"#,
        r#"{"model":"kiro:m","at":1000,"cost":8,"from":"server","by":"ana"}"#,
        r#"{"model":"m","at":1000,"cost":16}"#,
    ] {
        session.take(line);
    }
    let ties = Ties::new(&[], &[], (Path::new("/h"), Path::new("/h/tasks")));
    let used = session.used.iter();
    let rows: Vec<Row> = used
        .map(|used| tied(&ties, (Tie::Apart, &session), used))
        .collect();
    let all = Tally::of(&rows, &Filter::asked("edges=0,86400000").unwrap());
    for accounts in [&all.bars[0], &all.series, &all.parts[2]] {
        assert_eq!(accounts.len(), 3);
        assert_eq!(accounts["claude"].cost, Some(7.0));
        assert_eq!(accounts["kiro"].cost, Some(8.0));
        assert_eq!(accounts["-"].cost, Some(16.0));
    }
    let claude = Tally::of(&rows, &Filter::asked("account=claude").unwrap());
    assert_eq!((claude.total.cost, claude.total.calls), (Some(7.0), 3));
}

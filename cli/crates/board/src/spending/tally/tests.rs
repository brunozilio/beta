use super::{Row, Tally, account};
use crate::spending::filter::Filter;
use crate::spending::line::{From, Sum};
use crate::spending::ties::Tie;

fn row(at: i64, tie: Tie, (who, account, model): (&str, &str, &str), cost: Option<f64>) -> Row {
    Row {
        at,
        tie,
        model: model.to_uppercase(),
        parts: [who, "pay", account, model].map(str::to_string),
        marked: at > 1,
        sum: Sum {
            calls: 1,
            unpriced: u64::from(cost.is_none()),
            tokens: 10.0,
            cost,
            credits: None,
        },
    }
}

fn rows() -> Vec<Row> {
    vec![
        row(1, Tie::Task(0), ("ana", "server:a", "opus"), Some(1.0)),
        row(11, Tie::Task(0), ("ana", "own:k:ana", "opus"), Some(2.0)),
        row(12, Tie::Task(1), ("bia", "server:a", "mini"), None),
        row(13, Tie::Deleted, ("-", "server:a", "mini"), Some(4.0)),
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
    assert_eq!(tally.bars[0]["server:a"].cost, Some(1.0));
    assert_eq!(tally.bars[1]["own:k:ana"].cost, Some(2.0));
    assert_eq!(
        (tally.oldest, tally.names["opus"].as_str()),
        (Some(1), "OPUS")
    );
    assert_eq!((tally.series.len(), tally.marked), (2, Some(11)));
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
    let outside = row(2, Tie::Apart, ("ana", "server:z", "nano"), Some(8.0));
    let all: Vec<Row> = [vec![outside], rows()].into_iter().flatten().collect();
    let asked = |query: &str| Tally::of(&all, &Filter::asked(query).unwrap());
    let whole = asked("edges=0,10,20");
    assert_eq!((whole.total.cost, whole.apart.calls), (Some(15.0), 1));
    let tasks = asked("tasks=1&edges=0,10,20");
    assert_eq!((tasks.total.cost, tasks.apart.calls), (Some(7.0), 0));
    assert_eq!(tasks.deleted.cost, Some(4.0));
    assert!(!tasks.bars[0].contains_key("server:z"));
    assert!(!tasks.series.contains_key("server:z") && !tasks.parts[3].contains_key("nano"));
}

#[test]
fn an_account_is_named_by_whose_it_is() {
    assert_eq!(account(From::Own, "kiro", "sso:1"), "own:kiro:sso:1");
    assert_eq!(account(From::Server, "kiro", "ana"), "server:kiro");
    assert_eq!(account(From::Unknown, "kiro", "ana"), "unknown:kiro");
}

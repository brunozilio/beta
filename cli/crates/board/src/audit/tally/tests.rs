use super::{Spans, counts};
use crate::audit::{Filter, Ledger};
use crate::testing::Scratch;
use crate::value::{list, text, whole};
use json::Value;
use std::time::{Duration, Instant};
use sys::calendar::civil_from_days;

const START: i64 = 1_700_000_000;
const DAY: i64 = 86_400;

fn line(at: i64, (id, did, via): (&str, &str, &str)) -> String {
    let (year, month, day) = civil_from_days(at / DAY);
    let (hour, minute, second) = (at % DAY / 3600, at / 60 % 60, at % 60);
    let when = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z");
    format!(
        "{{\"at\":\"{when}\",\"id\":\"{id}\",\"name\":\"{}\",\"via\":\"{via}\",\"did\":\"{did}\"}}\n",
        id.to_uppercase()
    )
}

fn asked(folder: &Scratch, query: &str) -> Value {
    let filter = Filter::asked(query).unwrap();
    let spans = Spans::asked(query).unwrap();
    let file = folder.0.join("audit.jsonl");
    counts(&Ledger::default(), &file, (&filter, &spans)).unwrap()
}

fn seen(told: &Value, facet: &str) -> Vec<(String, i64)> {
    let each = list(told, facet).iter();
    each.map(|one| (text(one, "id").to_string(), whole(one, "count").unwrap()))
        .collect()
}

fn pairs(given: &[(&str, i64)]) -> Vec<(String, i64)> {
    let each = given.iter();
    each.map(|(name, count)| (name.to_string(), *count))
        .collect()
}

fn three_days() -> Scratch {
    let folder = Scratch::new("tally");
    let all = [
        line(START, ("ana", "run", "terminal")),
        line(START + 10, ("bia", "run refused", "web")),
        line(START + DAY, ("ana", "approve", "web")),
        line(START + 2 * DAY, ("ana", "run failed", "web")),
        line(START + 2 * DAY + 5, ("bia", "run", "web")),
    ];
    folder.write("audit.jsonl", &all.concat());
    folder
}

#[test]
fn each_facet_counts_what_choosing_it_would_show_under_the_other_filters() {
    let folder = three_days();
    let all = asked(&folder, "");
    assert_eq!(whole(&all, "total"), Some(5));
    assert_eq!(whole(&all, "oldest"), Some(START * 1000));
    assert_eq!(seen(&all, "who"), pairs(&[("ana", 3), ("bia", 2)]));
    assert_eq!(text(&list(&all, "who")[0], "name"), "ANA");
    assert_eq!(seen(&all, "did"), pairs(&[("run", 4), ("approve", 1)]));
    let mine = asked(&folder, "who=ana&did=run");
    assert_eq!(whole(&mine, "total"), Some(2));
    assert_eq!(seen(&mine, "who"), pairs(&[("ana", 2), ("bia", 2)]));
    assert_eq!(seen(&mine, "did"), pairs(&[("run", 2), ("approve", 1)]));
    assert_eq!(seen(&mine, "via"), pairs(&[("terminal", 1), ("web", 1)]));
    assert_eq!(seen(&mine, "outcome"), pairs(&[("done", 1), ("failed", 1)]));
    let nobody = asked(&folder, "who=eva");
    assert_eq!(whole(&nobody, "total"), Some(0));
    assert_eq!(seen(&nobody, "who"), pairs(&[("ana", 3), ("bia", 2)]));
}

#[test]
fn the_bars_and_the_periods_keep_their_counts_when_one_day_is_chosen() {
    let folder = three_days();
    let at = |day: i64| (START + day * DAY) * 1000;
    let spans = format!(
        "edges={},{},{},{}&periods={},{}",
        at(0),
        at(1),
        at(2),
        at(3),
        at(0),
        at(2)
    );
    let day = asked(&folder, &format!("{spans}&since={}&until={}", at(1), at(2)));
    assert_eq!(whole(&day, "total"), Some(1));
    let bars: Vec<String> = list(&day, "bars").iter().map(Value::to_json).collect();
    assert_eq!(bars, ["[2,1]", "[1,0]", "[2,1]"]);
    let periods: Vec<String> = list(&day, "periods").iter().map(Value::to_json).collect();
    assert_eq!(periods, ["5", "2"]);
    assert_eq!(seen(&day, "who"), pairs(&[("ana", 1)]));
    let refused = asked(&folder, &format!("{spans}&outcome=refused"));
    let bars: Vec<String> = list(&refused, "bars").iter().map(Value::to_json).collect();
    assert_eq!(bars, ["[1,1]", "[0,0]", "[0,0]"]);
}

#[test]
fn a_missing_audit_counts_nothing_and_wrong_spans_are_refused() {
    let folder = Scratch::new("tally");
    let none = asked(&folder, "edges=1,2");
    assert_eq!(whole(&none, "total"), Some(0));
    assert_eq!(none.get("oldest"), Some(&Value::Null));
    assert!(Spans::asked("edges=2,1").is_err());
    assert!(Spans::asked("edges=1,x").is_err());
    assert!(Spans::asked("periods=1,2,3,4,5,6,7,8,9").is_err());
    let many: Vec<String> = (1..200).map(|at| at.to_string()).collect();
    assert!(Spans::asked(&format!("edges={}", many.join(","))).is_err());
}

#[test]
fn many_records_are_counted_over_the_whole_file_and_again_at_once() {
    let folder = Scratch::new("tally");
    let ways = ["web", "terminal", "phone"];
    let each = |at: i64| {
        let who = if at % 3 == 0 { "ana" } else { "bia" };
        line(START + at * 200, (who, "run", ways[(at % 3) as usize]))
    };
    folder.write("audit.jsonl", &(0..20_000).map(each).collect::<String>());
    let ledger = Ledger::default();
    let file = folder.0.join("audit.jsonl");
    let ask = |query: &str| {
        let spans = Spans::asked(query).unwrap();
        counts(&ledger, &file, (&Filter::asked(query).unwrap(), &spans)).unwrap()
    };
    assert_eq!(whole(&ask(""), "total"), Some(20_000));
    let began = Instant::now();
    assert_eq!(whole(&ask("who=ana"), "total"), Some(6_667));
    assert!(began.elapsed() < Duration::from_millis(500));
}

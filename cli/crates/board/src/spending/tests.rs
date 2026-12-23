use super::{larger, ranked};
use crate::spending::line::Sum;

#[test]
fn the_dearest_come_first_and_one_with_no_price_by_its_tokens() {
    let sum = |cost: Option<f64>, tokens: f64| Sum {
        cost,
        tokens,
        ..Sum::default()
    };
    let all = [
        ("few", sum(None, 1.0)),
        ("dear", sum(Some(2.0), 1.0)),
        ("many", sum(None, 9.0)),
    ];
    let names = |most| -> Vec<&str> {
        let ranked = ranked(all.into_iter(), most);
        ranked.into_iter().map(|(name, _)| name).collect()
    };
    assert_eq!(names(9), ["dear", "many", "few"]);
    assert_eq!(names(1), ["dear"]);
    assert_eq!(larger(&all[0].1, &all[0].1), std::cmp::Ordering::Equal);
}

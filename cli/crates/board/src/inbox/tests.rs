use super::{FURTHEST, KEPT, Marks, change, key, of, until};
use crate::testing::Scratch;
use json::Value;

const NOW: u64 = 1_800_000_000_000;

fn keys(given: &[&str]) -> Vec<String> {
    given.iter().map(|each| each.to_string()).collect()
}

#[test]
fn an_item_key_is_short_plain_text_and_anything_else_is_refused() {
    let plain = "0000000a-0000-4000-8000-000000000000:question:mk1-2";
    assert_eq!(
        key(Some(&Value::String(plain.into()))),
        Ok(plain.to_string())
    );
    for wrong in ["", "a/b", "a b", "../x", &"k".repeat(121)] {
        let refused = key(Some(&Value::String(wrong.into()))).unwrap_err();
        assert!(refused.contains("name the item"), "{wrong}");
    }
    assert!(key(Some(&Value::Number(3.0))).is_err());
    assert!(key(None).is_err());
}

#[test]
fn a_snooze_ends_ahead_within_thirty_days_and_zero_or_null_wakes_it() {
    let at = |number: f64| Value::Number(number);
    assert_eq!(until(Some(&at((NOW + 1) as f64)), NOW), Ok(Some(NOW + 1)));
    assert_eq!(
        until(Some(&at((NOW + FURTHEST) as f64)), NOW),
        Ok(Some(NOW + FURTHEST))
    );
    assert_eq!(until(Some(&at(0.0)), NOW), Ok(None));
    assert_eq!(until(Some(&Value::Null), NOW), Ok(None));
    assert_eq!(until(None, NOW), Ok(None));
    for wrong in [NOW as f64, (NOW + FURTHEST + 1) as f64, -5.0, 1.5] {
        assert!(until(Some(&at(wrong)), NOW).is_err(), "{wrong}");
    }
    assert!(until(Some(&Value::String("soon".into())), NOW).is_err());
}

#[test]
fn marks_are_kept_per_person_and_survive_opening_again() {
    let folder = Scratch::new("inbox-kept");
    let read = change(&folder.0, ("ana", NOW), |marks| {
        marks.mark(&keys(&["a:1"]), NOW)
    });
    assert_eq!(read.unwrap().read, vec![("a:1".to_string(), NOW)]);
    change(&folder.0, ("bia", NOW), |marks| {
        marks.snooze("b:1", Some(NOW + 10))
    })
    .unwrap();
    let ana = of(&folder.0, "ana", NOW + 1).unwrap();
    assert_eq!(ana.read, vec![("a:1".to_string(), NOW)]);
    assert!(ana.snoozed.is_empty());
    let bia = of(&folder.0, "bia", NOW + 1).unwrap();
    assert_eq!(bia.snoozed, vec![("b:1".to_string(), NOW + 10)]);
    assert_eq!(of(&folder.0, "cid", NOW).unwrap(), Marks::default());
}

#[test]
fn snoozing_makes_the_item_unread_for_when_it_comes_back_and_waking_keeps_it_so() {
    let mut marks = Marks::default();
    marks.mark(&keys(&["a:1", "a:2"]), NOW);
    marks.snooze("a:1", Some(NOW + 5));
    assert_eq!(marks.read, vec![("a:2".to_string(), NOW)]);
    assert_eq!(marks.snoozed, vec![("a:1".to_string(), NOW + 5)]);
    marks.snooze("a:1", None);
    assert!(marks.snoozed.is_empty());
    marks.mark(&keys(&["a:2"]), NOW + 9);
    assert_eq!(marks.read, vec![("a:2".to_string(), NOW + 9)]);
}

#[test]
fn old_reads_and_past_snoozes_are_forgotten_and_each_list_is_bounded() {
    let mut marks = Marks::default();
    marks.mark(&keys(&["old"]), NOW - KEPT);
    marks.mark(&keys(&["new"]), NOW);
    marks.snooze("gone", Some(NOW));
    marks.snooze("later", Some(NOW + 1));
    let pruned = marks.pruned(NOW);
    assert_eq!(pruned.read, vec![("new".to_string(), NOW)]);
    assert_eq!(pruned.snoozed, vec![("later".to_string(), NOW + 1)]);
    let mut many = Marks::default();
    let all: Vec<String> = (0..600).map(|at| format!("k{at}")).collect();
    for (at, each) in all.iter().enumerate() {
        many.mark(std::slice::from_ref(each), NOW + at as u64);
    }
    let kept = many.pruned(NOW + 600).read;
    assert_eq!(kept.len(), 500);
    assert_eq!(kept[0].0, "k599");
}

#[test]
fn a_record_it_cannot_read_is_refused_never_written_over() {
    let folder = Scratch::new("inbox-broken");
    folder.write("inbox.json", "{not json");
    let refused = of(&folder.0, "ana", NOW).unwrap_err();
    assert!(refused.contains("fix or remove it"), "{refused}");
    assert!(change(&folder.0, ("ana", NOW), |_| ()).is_err());
    assert_eq!(folder.read("inbox.json"), "{not json");
    folder.write("inbox.json", "[]");
    assert!(of(&folder.0, "ana", NOW).is_err());
}

#[test]
fn entries_kept_badly_are_skipped_and_the_rest_read() {
    let folder = Scratch::new("inbox-mixed");
    let kept = r#"{"ana":{"read":{"ok:1":1800000000000,"bad key":1,"neg":-1},"snoozed":[]}}"#;
    folder.write("inbox.json", kept);
    let marks = of(&folder.0, "ana", NOW).unwrap();
    assert_eq!(marks.read, vec![("ok:1".to_string(), NOW)]);
    assert!(marks.snoozed.is_empty());
}

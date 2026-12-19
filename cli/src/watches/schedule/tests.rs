use super::*;
use crate::watches::tests::polling;

fn poll() -> Poll {
    match polling().trigger {
        Trigger::Poll(poll) => poll,
        Trigger::Clock | Trigger::Event(_) | Trigger::Webhook(_) => unreachable!(),
    }
}

fn answer() -> Vec<Value> {
    let body = r#"{"monitors":[{"id":1,"name":"API errors"},{"id":2,"name":"Latency"}]}"#;
    items(body, &poll()).unwrap()
}

#[test]
fn a_watch_is_due_once_its_minutes_have_passed_and_never_while_paused() {
    let watch = polling();
    let tally = Tally {
        last_ms: 1_000,
        ..Tally::default()
    };
    assert!(!due(&watch, &tally, 1_000 + 14 * MINUTE_MS, 0));
    assert!(due(&watch, &tally, 1_000 + 15 * MINUTE_MS, 0));
    let paused = Watch {
        paused: true,
        ..watch
    };
    assert!(!due(&paused, &tally, i64::MAX, 0));
}

#[test]
fn a_cron_watch_is_due_at_the_minute_it_names_in_local_time() {
    let watch = Watch {
        cron: "30 9 * * *".to_string(),
        trigger: Trigger::Clock,
        ..polling()
    };
    let day = 20_000 * 1_440 * MINUTE_MS;
    let at = |hour: i64, minute: i64| day + (hour * 60 + minute) * MINUTE_MS;
    let tally = Tally::default();
    assert!(!due(&watch, &tally, at(9, 29), 0));
    assert!(due(&watch, &tally, at(9, 30), 0));
    assert!(due(&watch, &tally, at(12, 30), -180));
    let ran = Tally {
        last_ms: at(9, 30),
        ..Tally::default()
    };
    assert!(!due(&watch, &ran, at(9, 31), 0));
    assert!(!due(&watch, &tally, at(10, 0), 0));
}

#[test]
fn items_are_found_by_a_dotted_path_and_a_wrong_one_says_so() {
    assert_eq!(answer().len(), 2);
    assert_eq!(title(&answer()[0], &poll()), "API errors");
    let nested = Poll {
        items: "data.list".to_string(),
        ..poll()
    };
    assert_eq!(items(r#"{"data":{"list":[]}}"#, &nested), Ok(Vec::new()));
    assert!(
        items("[]", &poll())
            .unwrap_err()
            .contains("has no `monitors`")
    );
    assert!(
        items("<html>", &poll())
            .unwrap_err()
            .contains("did not answer JSON")
    );
    let flat = Poll {
        items: String::new(),
        ..poll()
    };
    assert_eq!(items("[1]", &flat).unwrap().len(), 1);
}

#[test]
fn only_items_not_seen_start_runs_and_one_that_clears_can_start_again() {
    let first = fresh(&answer(), &poll(), &[], 5);
    assert_eq!(first.new.len(), 2);
    let again = fresh(&answer(), &poll(), &first.seen, 5);
    assert!(again.new.is_empty());
    let cleared = fresh(&answer()[1..], &poll(), &again.seen, 5);
    assert_eq!(cleared.seen, vec!["2".to_string()]);
    let back = fresh(&answer(), &poll(), &cleared.seen, 5);
    assert_eq!(back.new, vec![answer()[0].clone()]);
}

#[test]
fn a_burst_starts_at_most_the_limit_and_leaves_the_rest_for_the_next_check() {
    let first = fresh(&answer(), &poll(), &[], 1);
    assert_eq!((first.new.len(), first.seen.len()), (1, 1));
    let next = fresh(&answer(), &poll(), &first.seen, 1);
    assert_eq!(next.new, vec![answer()[1].clone()]);
}

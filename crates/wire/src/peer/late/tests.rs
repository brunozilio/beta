use super::{Abandoned, KEPT, Late};
use json::Value;

fn late(name: &str) -> Late {
    Late {
        method: name.to_string(),
        params: Value::Null,
    }
}

#[test]
fn an_abandoned_request_is_taken_once_by_its_id() {
    let mut abandoned = Abandoned::default();
    abandoned.keep(3, late("step.late"));
    assert_eq!(abandoned.take(4), None);
    assert_eq!(abandoned.take(3), Some(late("step.late")));
    assert_eq!(abandoned.take(3), None);
}

#[test]
fn past_the_limit_the_oldest_abandoned_request_is_forgotten() {
    let mut abandoned = Abandoned::default();
    for id in 0..=KEPT as u64 {
        abandoned.keep(id, late(&format!("m{id}")));
    }
    assert_eq!(abandoned.take(0), None);
    assert_eq!(abandoned.take(1), Some(late("m1")));
    assert_eq!(abandoned.take(KEPT as u64), Some(late(&format!("m{KEPT}"))));
}

#[test]
fn clearing_forgets_every_abandoned_request() {
    let mut abandoned = Abandoned::default();
    abandoned.keep(1, late("a"));
    abandoned.clear();
    assert_eq!(abandoned.take(1), None);
}

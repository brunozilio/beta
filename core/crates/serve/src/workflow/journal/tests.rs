use super::numbered;
use sdk::workflow::{Entry, Event};

fn entry(seq: u64) -> Entry {
    Entry {
        seq,
        at: 0,
        event: Event::TimerFired {
            timer: "t".to_string(),
        },
    }
}

#[test]
fn entries_numbered_from_one_without_gaps_are_taken() {
    assert!(numbered("r", &[entry(1), entry(2), entry(3)]).is_ok());
    assert!(numbered("r", &[]).is_ok());
}

#[test]
fn entries_out_of_order_or_with_a_gap_are_refused() {
    assert!(numbered("r", &[entry(1), entry(3)]).is_err());
    assert!(numbered("r", &[entry(2)]).is_err());
}

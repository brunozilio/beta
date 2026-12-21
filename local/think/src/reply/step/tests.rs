use super::{BURST, PROBE, Pace};

#[test]
fn the_first_turn_tries_the_draft_and_then_the_plain_way() {
    let mut pace = Pace::default();
    assert!(pace.wants_draft());
    pace.learn(true, 0.02, 1);
    assert!(!pace.wants_draft());
}

#[test]
fn the_faster_way_wins_until_a_probe_of_the_other() {
    let mut pace = Pace::default();
    pace.learn(true, 0.02, 4);
    pace.learn(false, 0.01, 1);
    let picks: Vec<bool> = (0..PROBE + BURST).map(|_| pace.wants_draft()).collect();
    assert!(picks[..PROBE - 1].iter().all(|draft| *draft));
    assert!(picks[PROBE - 1..].iter().all(|draft| !*draft));
}

#[test]
fn a_probe_measures_afresh() {
    let mut pace = Pace::default();
    pace.learn(true, 0.05, 1);
    pace.learn(false, 0.01, 1);
    for _ in 0..PROBE - 1 {
        assert!(!pace.wants_draft());
    }
    assert!(pace.wants_draft());
    pace.learn(true, 0.012, 3);
    for _ in 1..BURST {
        assert!(pace.wants_draft());
    }
    assert!(pace.wants_draft());
}

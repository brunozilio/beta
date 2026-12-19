use super::*;
use testkit::Memory;

fn ledger(files: &Memory) -> Ledger<'_> {
    Ledger {
        files,
        home: "/home",
    }
}

fn by(id: &str, beat_ms: i64) -> Carrier<'_> {
    Carrier { id, beat_ms }
}

#[test]
fn a_run_carried_by_a_live_process_is_not_taken_by_another() {
    let files = Memory::default();
    let ledger = ledger(&files);
    let alive = |_: &str, _: i64| true;
    assert_eq!(
        ledger.claim("r-1", &by("a:100", 1), &alive),
        Ok(Claimed::Taken)
    );
    assert_eq!(
        ledger.claim("r-1", &by("a:100", 2), &alive),
        Ok(Claimed::Taken)
    );
    assert_eq!(
        ledger.claim("r-1", &by("b:200", 3), &alive),
        Ok(Claimed::Held("a:100".to_string()))
    );
}

#[test]
fn the_judge_sees_the_last_beat_of_the_carrier() {
    let files = Memory::default();
    let ledger = ledger(&files);
    ledger
        .claim("r-1", &by("a:100", 1), &|_: &str, _: i64| true)
        .unwrap();
    ledger
        .claim("r-1", &by("a:100", 50), &|_: &str, _: i64| true)
        .unwrap();
    let fresh = |_: &str, beat: i64| beat >= 40;
    assert_eq!(
        ledger.claim("r-1", &by("b:200", 60), &fresh),
        Ok(Claimed::Held("a:100".to_string()))
    );
    let stale = |_: &str, beat: i64| beat >= 55;
    assert_eq!(
        ledger.claim("r-1", &by("b:200", 60), &stale),
        Ok(Claimed::Taken)
    );
}

#[test]
fn a_released_run_is_free_and_only_its_carrier_releases_it() {
    let files = Memory::default();
    let ledger = ledger(&files);
    let alive = |_: &str, _: i64| true;
    ledger.claim("r-1", &by("a:100", 1), &alive).unwrap();
    ledger.release("r-1", "b:200").unwrap();
    assert_eq!(
        ledger.claim("r-1", &by("c:300", 2), &alive),
        Ok(Claimed::Held("a:100".to_string()))
    );
    ledger.release("r-1", "a:100").unwrap();
    assert_eq!(
        ledger.claim("r-1", &by("c:300", 3), &alive),
        Ok(Claimed::Taken)
    );
}

#[test]
fn a_bad_run_id_is_refused_before_any_claim() {
    let files = Memory::default();
    let alive = |_: &str, _: i64| true;
    assert!(ledger(&files).claim("../x", &by("a:1", 1), &alive).is_err());
}

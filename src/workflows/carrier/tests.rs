use super::*;
use testkit::Memory;

fn ledger(files: &Memory) -> Ledger<'_> {
    Ledger {
        files,
        home: "/home",
    }
}

#[test]
fn a_run_carried_by_a_live_process_is_not_taken_by_another() {
    let files = Memory::default();
    let ledger = ledger(&files);
    let alive = |_: &str| true;
    assert_eq!(ledger.claim("r-1", "100", &alive), Ok(Claimed::Taken));
    assert_eq!(ledger.claim("r-1", "100", &alive), Ok(Claimed::Taken));
    assert_eq!(
        ledger.claim("r-1", "200", &alive),
        Ok(Claimed::Held("100".to_string()))
    );
}

#[test]
fn a_run_left_by_a_process_that_ended_is_taken_over() {
    let files = Memory::default();
    let ledger = ledger(&files);
    ledger.claim("r-1", "100", &|_: &str| true).unwrap();
    let gone = |carrier: &str| carrier != "100";
    assert_eq!(ledger.claim("r-1", "200", &gone), Ok(Claimed::Taken));
}

#[test]
fn a_released_run_is_free_and_only_its_carrier_releases_it() {
    let files = Memory::default();
    let ledger = ledger(&files);
    let alive = |_: &str| true;
    ledger.claim("r-1", "100", &alive).unwrap();
    ledger.release("r-1", "200").unwrap();
    assert_eq!(
        ledger.claim("r-1", "300", &alive),
        Ok(Claimed::Held("100".to_string()))
    );
    ledger.release("r-1", "100").unwrap();
    assert_eq!(ledger.claim("r-1", "300", &alive), Ok(Claimed::Taken));
}

#[test]
fn a_bad_run_id_is_refused_before_any_claim() {
    let files = Memory::default();
    assert!(ledger(&files).claim("../x", "1", &|_: &str| true).is_err());
}

use super::*;
use testkit::Memory;

fn entry(seq: u64) -> Value {
    json::parse(&format!(
        r#"{{"seq":{seq},"at":1,"event":{{"type":"TimerFired","timer":"t"}}}}"#
    ))
    .unwrap()
}

#[test]
fn entries_are_appended_only_where_the_journal_ends() {
    let files = Memory::default();
    let ledger = Ledger {
        files: &files,
        home: "/home",
    };
    assert_eq!(ledger.entries("r-1"), Ok(Vec::new()));
    ledger.append("r-1", 0, &[entry(1), entry(2)]).unwrap();
    let late = ledger.append("r-1", 1, &[entry(2)]);
    assert!(matches!(late, Err(Refused::Conflict(_))));
    ledger.append("r-1", 2, &[entry(3)]).unwrap();
    assert_eq!(ledger.entries("r-1").unwrap().len(), 3);
}

#[test]
fn a_child_run_id_is_kept_in_a_folder_of_its_own_and_a_bad_id_is_refused() {
    let files = Memory::default();
    let ledger = Ledger {
        files: &files,
        home: "/home",
    };
    ledger.append("r-1/sub.1", 0, &[entry(1)]).unwrap();
    assert!(files.exists("/home/workflows/runs/r-1%2fsub%2e1/journal.jsonl"));
    assert!(ledger.entries("../x").is_err());
    assert!(ledger.entries("a//b").is_err());
    assert!(ledger.entries("a b").is_err());
}

#[test]
fn records_are_listed_newest_first_and_a_parked_run_is_due_at_its_wake() {
    let files = Memory::default();
    let ledger = Ledger {
        files: &files,
        home: "/home",
    };
    let older = Record {
        run: "a".to_string(),
        workflow: "release".to_string(),
        status: PARKED.to_string(),
        wake_ms: 100,
        signals: vec!["approved".to_string()],
        started_ms: 1,
        ..Record::default()
    };
    let newer = Record {
        run: "b".to_string(),
        status: "completed".to_string(),
        started_ms: 2,
        ..Record::default()
    };
    ledger.keep(&older).unwrap();
    ledger.keep(&newer).unwrap();
    let runs: Vec<String> = ledger.records().into_iter().map(|each| each.run).collect();
    assert_eq!(runs, vec!["b", "a"]);
    assert_eq!(ledger.record("a"), Ok(older.clone()));
    assert!(ledger.due(99).is_empty());
    assert_eq!(ledger.due(100), vec![older]);
    assert!(newer.ended());
    assert!(
        ledger
            .record("missing")
            .unwrap_err()
            .contains("no workflow run")
    );
}

#[test]
fn a_run_keeps_a_log_of_what_it_did() {
    let files = Memory::default();
    let ledger = Ledger {
        files: &files,
        home: "/home",
    };
    assert_eq!(ledger.log("r-1"), "");
    ledger.note("r-1", "step test done").unwrap();
    ledger.note("r-1", "completed").unwrap();
    assert_eq!(ledger.log("r-1"), "step test done\ncompleted\n");
}

#[test]
fn an_append_leaves_no_lock_behind() {
    let files = Memory::default();
    let ledger = Ledger {
        files: &files,
        home: "/home",
    };
    ledger.append("r-1", 0, &[entry(1)]).unwrap();
    assert!(!files.exists("/home/workflows/runs/r-1/journal.jsonl.lock"));
    ledger.append("r-1", 1, &[entry(2)]).unwrap();
}

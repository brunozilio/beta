use super::*;
use crate::store::tests::store;
use testkit::{Memory, said};

const FILE: &str = "/home/sessions/0001-a.jsonl";

#[test]
fn a_session_that_another_one_resumed_stops_saving_and_says_how_to_take_it_back() {
    let files = Memory::default();
    let kept = store(&files);
    kept.append_as("0001-a", &[said("one")], "first").unwrap();
    claim(&files, FILE, "second").unwrap();
    let resumed = kept.load("0001-a").unwrap();
    let refused = kept.append_as("0001-a", &[said("late")], "first");
    let problem = refused.unwrap_err();
    assert!(problem.contains("opened by another session"), "{problem}");
    assert!(problem.contains("/resume 0001-a"), "{problem}");
    kept.append_as("0001-a", &[said("two")], "second").unwrap();
    let compacted = [said("summary of one and two")];
    kept.rewrite_as("0001-a", &compacted, "second").unwrap();
    assert!(kept.rewrite_as("0001-a", &resumed, "first").is_err());
    assert_eq!(kept.load("0001-a").unwrap(), compacted.to_vec());
}

#[test]
fn the_session_that_lost_a_conversation_takes_it_back_by_resuming_it() {
    let files = Memory::default();
    let kept = store(&files);
    kept.append_as("0001-a", &[said("one")], "first").unwrap();
    claim(&files, FILE, "second").unwrap();
    claim(&files, FILE, "first").unwrap();
    kept.append_as("0001-a", &[said("two")], "first").unwrap();
    assert!(kept.append_as("0001-a", &[said("no")], "second").is_err());
    assert_eq!(kept.load("0001-a").unwrap().len(), 2);
}

#[test]
fn a_conversation_nobody_claimed_belongs_to_the_first_session_that_saves_it() {
    let files = Memory::default();
    let kept = store(&files);
    files.write(FILE, "").unwrap();
    kept.append("0001-a", &[said("one")]).unwrap();
    kept.rewrite("0001-a", &[said("only")]).unwrap();
    kept.claim("0001-a").unwrap();
    assert_eq!(files.read("/home/sessions/0001-a.owner").unwrap(), me());
    assert!(kept.append_as("0001-a", &[said("no")], "other").is_err());
    assert!(!files.exists("/home/sessions/0001-a.jsonl.lock"));
}

#[test]
fn a_claim_and_a_save_made_together_never_let_a_late_message_slip_in() {
    for round in 0..50 {
        let files = Memory::default();
        let kept = store(&files);
        kept.append_as("0001-a", &[said("one")], "first").unwrap();
        let seen = std::thread::scope(|scope| {
            let late = scope.spawn(|| kept.append_as("0001-a", &[said("late")], "first"));
            let taker = scope.spawn(|| {
                claim(&files, FILE, "second").unwrap();
                kept.load("0001-a").unwrap().len()
            });
            let saved = late.join().unwrap().is_ok();
            (saved, taker.join().unwrap())
        });
        let on_disk = kept.load("0001-a").unwrap().len();
        assert_eq!(seen.1, on_disk, "round {round}: {seen:?}");
    }
}

#[test]
fn claiming_a_conversation_that_was_never_saved_leaves_nothing_behind() {
    let files = Memory::default();
    store(&files).claim("0009-z").unwrap();
    assert!(!files.exists("/home/sessions"));
}

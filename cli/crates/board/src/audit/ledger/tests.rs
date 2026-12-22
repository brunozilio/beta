use super::Ledger;
use crate::audit::Filter;
use crate::testing::Scratch;
use std::fs::OpenOptions;
use std::io::Write;

fn count(ledger: &Ledger, folder: &Scratch, query: &str) -> usize {
    let filter = Filter::asked(query).unwrap();
    let file = folder.0.join("audit.jsonl");
    let read = ledger.read(&file, &filter, |kept| {
        (0..kept.lines.len()).filter(|at| kept.said(*at)).count()
    });
    read.unwrap()
}

#[test]
fn a_line_added_later_is_counted_and_one_still_being_written_waits() {
    let folder = Scratch::new("ledger");
    let ledger = Ledger::default();
    assert_eq!(count(&ledger, &folder, ""), 0);
    folder.write(
        "audit.jsonl",
        "{\"did\":\"run\",\"task\":\"One\"}\nnot json\n",
    );
    assert_eq!(count(&ledger, &folder, "q=one"), 1);
    let file = folder.0.join("audit.jsonl");
    let mut open = OpenOptions::new().append(true).open(file).unwrap();
    open.write_all(b"{\"did\":\"stop\",\"task\":\"one\"")
        .unwrap();
    assert_eq!(count(&ledger, &folder, "q=one"), 1);
    open.write_all(b"}\n{\"did\":\"run\",\"task\":\"two\"}\n")
        .unwrap();
    assert_eq!(count(&ledger, &folder, "q=one"), 2);
    assert_eq!(count(&ledger, &folder, "q=two"), 1);
    assert_eq!(count(&ledger, &folder, ""), 3);
}

#[test]
fn a_file_that_was_replaced_by_a_shorter_one_is_read_again() {
    let folder = Scratch::new("ledger");
    let ledger = Ledger::default();
    folder.write("audit.jsonl", &"{\"did\":\"run\"}\n".repeat(9));
    assert_eq!(count(&ledger, &folder, ""), 9);
    folder.write("audit.jsonl", "{\"did\":\"stop\"}\n");
    assert_eq!(count(&ledger, &folder, ""), 1);
}

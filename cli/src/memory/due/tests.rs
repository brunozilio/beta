use super::{DAY_MS, due};
use sdk::ports::Files;
use testkit::Memory;

fn memory() -> String {
    format!("/work/{}/memory", toolbox::brand::folder())
}

#[test]
fn nothing_is_counted_or_consolidated_without_an_index() {
    let disk = Memory::default();
    assert!(due(&disk, "/work", DAY_MS * 10).is_none());
    assert!(!disk.exists(&format!("{}/.consolidated", memory())));
}

#[test]
fn the_fifth_session_a_day_after_the_last_pass_is_due_and_starts_the_count_again() {
    let disk = Memory::default();
    disk.write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
        .unwrap();
    let now = DAY_MS * 10;
    for _ in 0..4 {
        assert!(due(&disk, "/work", now).is_none());
    }
    assert!(due(&disk, "/work", now).is_some());
    for _ in 0..5 {
        assert!(due(&disk, "/work", now + DAY_MS - 1).is_none());
    }
    assert!(due(&disk, "/work", now + DAY_MS).is_some());
}

#[test]
fn a_pass_that_could_not_start_leaves_the_count_as_it_was() {
    let disk = Memory::default();
    disk.write(&format!("{}/MEMORY.md", memory()), "- [A](a.md) — a")
        .unwrap();
    let marker = format!("{}/.consolidated", memory());
    for _ in 0..4 {
        due(&disk, "/work", DAY_MS);
    }
    let before = disk.read(&marker).unwrap();
    due(&disk, "/work", DAY_MS).unwrap().undo(&disk);
    assert_eq!(disk.read(&marker).unwrap(), before);
    assert!(due(&disk, "/work", DAY_MS).is_some());
}

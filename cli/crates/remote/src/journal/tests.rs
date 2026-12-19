use super::{note, path, stamp, tail};
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_time_is_written_in_utc() {
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(stamp(1_797_652_109), "2026-12-19T03:48:29Z");
}

#[test]
fn each_note_is_one_line_of_a_private_file_and_the_tail_keeps_the_last() {
    let home = std::env::temp_dir().join(format!("remote-journal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(tail(&home, 5), "");
    note(&home, "first");
    note(&home, "second\nforged");
    let kept = tail(&home, 1);
    assert!(kept.ends_with("second forged"), "{kept}");
    assert_eq!(tail(&home, 9).lines().count(), 2);
    let mode = path(&home).metadata().unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

use super::Changed;
use crate::hooks::reminders::testing::{Bed, past};
use sdk::Reminder;
use sdk::ports::Files;

#[test]
fn a_file_read_then_changed_outside_is_named_once_and_a_removed_one_is_dropped() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    bed.disk.write("/work/a.rs", "one").unwrap();
    bed.disk.write("/work/b.rs", "two").unwrap();
    let changed = Changed::default();
    changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, true), false);
    changed.after(
        &ctx,
        &past("Edit", r#"{"file_path":"/work/b.rs"}"#, true),
        true,
    );
    changed.after(&ctx, &past("Grep", r#"{"file_path":"c.rs"}"#, true), true);
    assert_eq!(changed.message(&ctx, false), None);
    bed.disk.write("/work/a.rs", "uno").unwrap();
    let said = changed.message(&ctx, false).unwrap();
    assert!(said.contains("/work/a.rs") && !said.contains("b.rs"));
    assert!(said.contains("another session") && said.contains("never tell the person"));
    assert_eq!(changed.message(&ctx, false), None);
    bed.disk.remove("/work/b.rs").unwrap();
    let said = changed.message(&ctx, false).unwrap();
    assert!(said.contains("no longer there: /work/b.rs"));
    assert_eq!(changed.message(&ctx, false), None);
}

#[test]
fn a_failed_call_and_a_new_conversation_forget_the_files() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    bed.disk.write("/work/a.rs", "one").unwrap();
    let changed = Changed::default();
    changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, false), true);
    bed.disk.write("/work/a.rs", "uno").unwrap();
    assert_eq!(changed.message(&ctx, false), None);
    changed.after(&ctx, &past("Read", r#"{"file_path":"a.rs"}"#, true), true);
    changed.begin();
    bed.disk.write("/work/a.rs", "eins").unwrap();
    assert_eq!(changed.message(&ctx, false), None);
}

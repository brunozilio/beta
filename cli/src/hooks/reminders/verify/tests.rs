use super::Verify;
use crate::hooks::reminders::testing::{Bed, past};

#[test]
fn an_answer_after_an_edit_with_nothing_run_is_sent_back_once_per_message() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let verify = Verify::default();
    verify.after(&ctx, &past("Edit", "{}", true), true);
    let note = verify.stopping(&ctx, "Done.").unwrap();
    assert!(note.contains("Run the relevant build or tests"));
    assert_eq!(verify.stopping(&ctx, "Done."), None);
    verify.message(&ctx, false);
    assert_eq!(verify.stopping(&ctx, "Done."), None);
    verify.after(&ctx, &past("Write", "{}", true), true);
    assert!(verify.stopping(&ctx, "Done.").is_some());
}

#[test]
fn a_command_run_after_the_last_change_is_enough() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let verify = Verify::default();
    verify.after(&ctx, &past("Edit", "{}", true), true);
    verify.after(&ctx, &past("Bash", "{}", false), true);
    assert_eq!(verify.stopping(&ctx, "Done."), None);
    verify.after(
        &ctx,
        &past(
            "Bash",
            r#"{"command":"make","run_in_background":true}"#,
            true,
        ),
        true,
    );
    verify.after(&ctx, &past("Write", "{}", true), true);
    verify.after(&ctx, &past("Read", "{}", true), true);
    assert!(verify.stopping(&ctx, "Done.").is_some());
}

#[test]
fn a_result_the_board_checked_as_it_was_delivered_needs_no_build() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let verify = Verify::default();
    verify.after(&ctx, &past("Write", "{}", true), true);
    verify.after(&ctx, &past("TaskResult", "{}", true), true);
    assert_eq!(verify.stopping(&ctx, "Done."), None);
}

#[test]
fn nothing_changed_by_the_main_agent_is_never_sent_back() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let verify = Verify::default();
    verify.after(&ctx, &past("Read", "{}", true), true);
    verify.after(&ctx, &past("Edit", "{}", false), true);
    verify.after(&ctx, &past("Edit", "{}", true), false);
    assert_eq!(verify.stopping(&ctx, "Done."), None);
}

#[test]
fn starting_again_forgets_a_change() {
    let bed = Bed::default();
    let ctx = bed.ctx();
    let verify = Verify::default();
    verify.after(&ctx, &past("Edit", "{}", true), true);
    verify.begin();
    assert_eq!(verify.stopping(&ctx, "Done."), None);
}

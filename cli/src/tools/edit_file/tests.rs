use super::*;
use testkit::{Rig, args};

fn rig() -> Rig {
    Rig::new().with_file("/work/a.txt", "one\ntwo\ntwo\n")
}

#[test]
fn replaces_a_unique_match() {
    let rig = rig();
    EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"1"}"#),
        )
        .unwrap();
    assert_eq!(rig.content("/work/a.txt"), "1\ntwo\ntwo\n");
}

#[test]
fn an_absent_old_text_tells_the_model_to_read_again() {
    let rig = rig();
    let err = EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"zzz","new_string":"1"}"#),
        )
        .unwrap_err();
    assert!(err.contains("not found") && err.contains("read the file again"));
}

#[test]
fn a_repeated_old_text_asks_for_context_or_replace_all() {
    let rig = rig();
    let err = EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"two","new_string":"2"}"#),
        )
        .unwrap_err();
    assert!(err.contains("2 times") && err.contains("replace_all"));
    assert_eq!(rig.content("/work/a.txt"), "one\ntwo\ntwo\n");
}

#[test]
fn replace_all_changes_every_occurrence() {
    let rig = rig();
    let out = EditFile
        .run(
            &rig.ctx(),
            &args(
                r#"{"file_path":"a.txt","old_string":"two","new_string":"2","replace_all":true}"#,
            ),
        )
        .unwrap();
    assert_eq!(rig.content("/work/a.txt"), "one\n2\n2\n");
    assert!(out.contains("2 occurrence"));
}

#[test]
fn identical_old_and_new_are_refused() {
    let rig = rig();
    let err = EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"one"}"#),
        )
        .unwrap_err();
    assert!(err.contains("identical"));
}

#[test]
fn preview_is_a_unified_diff_the_screen_can_read() {
    let rig = rig();
    let diff = EditFile
        .preview(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","old_string":"one","new_string":"1"}"#),
        )
        .unwrap();
    assert!(diff.contains("-one\n+1\n"));
    assert_eq!(ui::diffview::target(&diff), Some(("a.txt", false)));
    assert_eq!(rig.content("/work/a.txt"), "one\ntwo\ntwo\n");
}

#[test]
fn preview_is_absent_when_the_edit_would_fail() {
    let rig = rig();
    let preview = EditFile.preview(
        &rig.ctx(),
        &args(r#"{"file_path":"a.txt","old_string":"q","new_string":"1"}"#),
    );
    assert_eq!(preview, None);
}

#[test]
fn is_not_read_only_and_exposes_its_path() {
    assert!(!EditFile.read_only());
    assert_eq!(EditFile.paths(&args(r#"{"file_path":"a"}"#)), vec!["a"]);
}

#[test]
fn whitespace_alone_can_be_replaced_but_an_empty_old_text_cannot() {
    let rig = Rig::new().with_file("/work/t.txt", "a\tb\n");
    EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"t.txt","old_string":"\t","new_string":"  "}"#),
        )
        .unwrap();
    assert_eq!(rig.content("/work/t.txt"), "a  b\n");
    let error = EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"t.txt","old_string":"","new_string":"x"}"#),
        )
        .unwrap_err();
    assert!(error.contains("old_string is empty"), "{error}");
}

#[test]
fn an_edit_through_dot_dot_changes_the_file_the_path_names() {
    let rig = Rig::new().with_file("/work/a.txt", "one\n");
    EditFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"zz/../a.txt","old_string":"one","new_string":"two"}"#),
        )
        .unwrap();
    assert_eq!(rig.content("/work/a.txt"), "two\n");
}

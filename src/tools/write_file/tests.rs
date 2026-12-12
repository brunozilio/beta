use super::*;
use testkit::{Rig, args};

#[test]
fn writes_a_new_file_under_the_root() {
    let rig = Rig::new();
    let out = WriteFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"src/a.rs","content":"x\ny\n"}"#),
        )
        .unwrap();
    assert_eq!(rig.content("/work/src/a.rs"), "x\ny\n");
    assert!(out.contains("2 lines"));
}

#[test]
fn a_new_file_previews_as_all_additions() {
    let rig = Rig::new();
    let diff = WriteFile
        .preview(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","content":"x\ny\n"}"#),
        )
        .unwrap();
    assert_eq!(diff, "--- a.txt\n+++ a.txt\n@@ -0,0 +1,2 @@\n+x\n+y\n");
    assert_eq!(ui::diffview::target(&diff), Some(("a.txt", true)));
}

#[test]
fn an_existing_file_previews_the_changed_lines() {
    let rig = Rig::new().with_file("/work/a.txt", "x\ny\n");
    let diff = WriteFile
        .preview(
            &rig.ctx(),
            &args(r#"{"file_path":"a.txt","content":"x\nz\n"}"#),
        )
        .unwrap();
    assert!(diff.contains("-y\n+z\n"));
    assert_eq!(ui::diffview::target(&diff), Some(("a.txt", false)));
}

#[test]
fn identical_content_has_no_preview() {
    let rig = Rig::new().with_file("/work/a.txt", "x\n");
    let preview = WriteFile.preview(
        &rig.ctx(),
        &args(r#"{"file_path":"a.txt","content":"x\n"}"#),
    );
    assert_eq!(preview, None);
}

#[test]
fn a_missing_content_says_what_to_pass() {
    let rig = Rig::new();
    let err = WriteFile
        .run(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
        .unwrap_err();
    assert!(err.contains("content is missing"));
}

#[test]
fn is_not_read_only_and_exposes_its_path() {
    assert!(!WriteFile.read_only());
    assert_eq!(WriteFile.paths(&args(r#"{"file_path":"a"}"#)), vec!["a"]);
}

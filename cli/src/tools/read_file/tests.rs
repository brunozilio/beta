use super::*;
use testkit::{Rig, args};

fn rig() -> Rig {
    Rig::new().with_file("/work/a.txt", "one\ntwo\nthree\n")
}

#[test]
fn reads_with_line_numbers_from_a_relative_path() {
    let rig = rig();
    let out = ReadFile
        .run(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
        .unwrap();
    assert_eq!(out, "     1\tone\n     2\ttwo\n     3\tthree");
}

#[test]
fn a_long_file_is_read_in_parts_from_an_offset() {
    let text: String = (1..=3000).map(|n| format!("line {n}\n")).collect();
    let rig = Rig::new().with_file("/work/big.txt", &text);
    let first = ReadFile
        .run(&rig.ctx(), &args(r#"{"file_path":"big.txt"}"#))
        .unwrap();
    assert_eq!(first.lines().count(), 2001);
    assert!(first.ends_with("... 1000 more lines; read on with offset 2001"));
    let part = ReadFile
        .run(
            &rig.ctx(),
            &args(r#"{"file_path":"big.txt","offset":2,"limit":1}"#),
        )
        .unwrap();
    assert_eq!(
        part,
        "     2\tline 2\n... 2998 more lines; read on with offset 3"
    );
    let past = ReadFile.run(
        &rig.ctx(),
        &args(r#"{"file_path":"big.txt","offset":4000}"#),
    );
    assert!(past.unwrap().contains("past its end"));
}

#[test]
fn a_script_reads_the_text_itself() {
    let rig = rig();
    let whole = ReadFile
        .run_whole(&rig.ctx(), &args(r#"{"file_path":"a.txt"}"#))
        .unwrap();
    assert_eq!(whole.text, "one\ntwo\nthree\n");
}

#[test]
fn a_script_is_told_to_read_an_image_outside_the_script() {
    let rig = Rig::new().with_file("/work/shot.png", "PNGDATA");
    let refused = ReadFile
        .run_whole(&rig.ctx(), &args(r#"{"file_path":"shot.png"}"#))
        .unwrap_err();
    assert!(refused.contains("call Read on it directly, outside REPL"));
}

#[test]
fn an_image_is_shown_to_the_model() {
    let rig = Rig::new().with_file("/work/shot.png", "PNGDATA");
    let out = ReadFile
        .run_output(&rig.ctx(), &args(r#"{"file_path":"shot.png"}"#))
        .unwrap();
    assert_eq!(out.text, "Read the image /work/shot.png (7 bytes)");
    assert_eq!(out.images[0].media_type, "image/png");
    assert_eq!(out.images[0].data, encoding::base64::encode(b"PNGDATA"));
}

#[test]
fn a_pdf_gives_the_text_of_its_pages() {
    let said = |status: i32, text: &str| {
        Ok(sdk::ports::Output {
            status,
            text: text.to_string(),
        })
    };
    let rig = Rig::new()
        .shell_says(said(0, "Chapter one"))
        .shell_says(said(127, "sh: pdftotext: not found"));
    let input = args(r#"{"file_path":"book.pdf","pages":"3-4"}"#);
    let out = ReadFile.run_output(&rig.ctx(), &input).unwrap();
    assert_eq!(out.text, "/work/book.pdf, pages 3 to 4:\nChapter one");
    let calls = rig.shell.calls.lock().unwrap().clone();
    assert_eq!(calls[0].0, "pdftotext -layout -f 3 -l 4 '/work/book.pdf' -");
    let missing = ReadFile.run_output(&rig.ctx(), &input).unwrap_err();
    assert!(missing.contains("needs pdftotext"));
    assert!(range(Some("1-30")).unwrap_err().contains("at most 20"));
    assert!(range(Some("x")).is_err());
    assert_eq!(range(None), Ok((1, 10)));
}

#[test]
fn a_very_long_line_is_cut() {
    let rig = Rig::new().with_file("/work/wide.txt", &"x".repeat(2500));
    let out = ReadFile
        .run(&rig.ctx(), &args(r#"{"file_path":"wide.txt"}"#))
        .unwrap();
    assert!(out.ends_with("... (line cut)") && out.len() < 2100);
}

#[test]
fn a_missing_file_reports_the_resolved_path() {
    let rig = rig();
    let err = ReadFile
        .run(&rig.ctx(), &args(r#"{"file_path":"b.txt"}"#))
        .unwrap_err();
    assert!(err.contains("/work/b.txt"));
}

#[test]
fn an_empty_path_says_what_to_pass() {
    let rig = rig();
    let err = ReadFile
        .run(&rig.ctx(), &args(r#"{"file_path":""}"#))
        .unwrap_err();
    assert!(err.contains("non-empty"));
}

#[test]
fn is_read_only_and_exposes_its_path() {
    assert!(ReadFile.read_only());
    assert_eq!(
        ReadFile.paths(&args(r#"{"file_path":"a.txt"}"#)),
        vec!["a.txt"]
    );
}

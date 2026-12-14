use super::*;
use sdk::ports::Files;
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

#[test]
fn a_path_with_dot_dot_is_written_where_it_is_judged_and_nowhere_else() {
    let rig = Rig::new();
    let input =
        args(r#"{"file_path":".agents/worktrees/t1/zz/../../../../src/main.rs","content":"x\n"}"#);
    let out = WriteFile.run(&rig.ctx(), &input).unwrap();
    assert!(out.ends_with("to /work/src/main.rs"), "{out}");
    assert_eq!(rig.content("/work/src/main.rs"), "x\n");
    assert_eq!(rig.content("/work/.agents/worktrees/t1/zz/src/main.rs"), "");
}

struct Linked(testkit::Memory);

impl Files for Linked {
    fn read(&self, path: &str) -> Result<String, String> {
        self.0.read(path)
    }
    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.write(path, text)
    }
    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        self.0.append(path, text)
    }
    fn list(&self, folder: &str) -> Result<Vec<sdk::ports::Entry>, String> {
        self.0.list(folder)
    }
    fn exists(&self, path: &str) -> bool {
        self.0.exists(path)
    }
    fn remove(&self, path: &str) -> Result<(), String> {
        self.0.remove(path)
    }
    fn real(&self, path: &str) -> String {
        path.replace("/work/notes.md", "/home/.zshenv")
    }
}

#[test]
fn a_linked_file_is_written_at_the_real_path_the_guards_judged() {
    let rig = Rig::new();
    let files = Linked(testkit::Memory::default());
    let ctx = ToolCtx {
        files: &files,
        ..rig.ctx()
    };
    let input = args(r#"{"file_path":"notes.md","content":"x"}"#);
    let judged = WriteFile.declared(&ctx, &input);
    assert_eq!(judged, vec!["/home/.zshenv".to_string()]);
    WriteFile.run(&ctx, &input).unwrap();
    assert_eq!(files.0.read("/home/.zshenv").unwrap(), "x");
    assert!(files.0.read("/work/notes.md").is_err());
}

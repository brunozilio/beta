use super::*;
use crate::tools::all;
use sdk::ports::{Entry, Files};
use std::sync::atomic::{AtomicBool, Ordering};
use testkit::{Memory, Rig, args};

#[derive(Default)]
struct Swapping {
    kept: Memory,
    swapped: AtomicBool,
}

impl Files for Swapping {
    fn read(&self, path: &str) -> Result<String, String> {
        self.kept.read(path)
    }

    fn write(&self, path: &str, text: &str) -> Result<(), String> {
        self.kept.write(path, text)
    }

    fn append(&self, path: &str, text: &str) -> Result<(), String> {
        self.kept.append(path, text)
    }

    fn list(&self, folder: &str) -> Result<Vec<Entry>, String> {
        self.kept.list(folder)
    }

    fn exists(&self, path: &str) -> bool {
        self.kept.exists(path)
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        self.kept.remove(path)
    }

    fn real(&self, path: &str) -> String {
        match self.swapped.load(Ordering::SeqCst) {
            true => path.replace("/work/swapped", "/elsewhere"),
            false => path.to_string(),
        }
    }
}

fn judged_then_swapped(tool: &str, input: &str, before: &[(&str, &str)]) -> Swapping {
    let (rig, files) = (Rig::new(), Swapping::default());
    for (path, text) in before {
        files.write(path, text).unwrap();
    }
    let ctx = ToolCtx {
        files: &files,
        ..rig.ctx()
    };
    let tools = all();
    let tool = tools.iter().find(|each| each.name() == tool).unwrap();
    let judged = tool.declared(&ctx, &args(input));
    assert!(judged[0].starts_with("/work/swapped/"), "{judged:?}");
    files.swapped.store(true, Ordering::SeqCst);
    tool.run(&ctx, &args(input)).unwrap();
    files
}

#[test]
fn a_file_is_written_where_it_was_judged_even_when_its_folder_now_leads_elsewhere() {
    let input = r#"{"file_path":"swapped/write.md","content":"new"}"#;
    let files = judged_then_swapped("Write", input, &[]);
    assert_eq!(files.read("/work/swapped/write.md").unwrap(), "new");
    assert!(!files.exists("/elsewhere"));
}

#[test]
fn an_edit_reads_and_writes_the_file_that_was_judged() {
    let input = r#"{"file_path":"swapped/edit.md","old_string":"old","new_string":"new"}"#;
    let before = [
        ("/work/swapped/edit.md", "old text"),
        ("/elsewhere/edit.md", "old secret"),
    ];
    let files = judged_then_swapped("Edit", input, &before);
    assert_eq!(files.read("/work/swapped/edit.md").unwrap(), "new text");
    assert_eq!(files.read("/elsewhere/edit.md").unwrap(), "old secret");
}

#[test]
fn a_notebook_is_changed_where_it_was_judged() {
    let input = r#"{"notebook_path":"swapped/n.ipynb","cell_id":"a","new_source":"new"}"#;
    let cell = r#"{"cells":[{"id":"a","cell_type":"code","source":"old"}]}"#;
    let before = [
        ("/work/swapped/n.ipynb", cell),
        ("/elsewhere/n.ipynb", cell),
    ];
    let files = judged_then_swapped("NotebookEdit", input, &before);
    assert!(files.read("/work/swapped/n.ipynb").unwrap().contains("new"));
    assert_eq!(files.read("/elsewhere/n.ipynb").unwrap(), cell);
}

#[test]
fn a_path_nobody_judged_lands_where_it_leads_now() {
    let (rig, files) = (Rig::new(), Swapping::default());
    files.swapped.store(true, Ordering::SeqCst);
    let ctx = ToolCtx {
        files: &files,
        ..rig.ctx()
    };
    let landed = crate::tools::args::landing(&ctx, "swapped/unjudged.md");
    assert_eq!(landed, "/elsewhere/unjudged.md");
    assert_eq!(declared(&ctx, &["~/x".to_string()]), ["~/x"]);
    assert_eq!(place("/work/~/x"), None);
}

#[test]
fn a_read_gives_the_file_that_was_judged_not_the_one_its_path_leads_to_later() {
    let (rig, files) = (Rig::new(), Swapping::default());
    files.write("/work/swapped/r.md", "asked").unwrap();
    files.write("/elsewhere/r.md", "judged").unwrap();
    files.swapped.store(true, Ordering::SeqCst);
    let ctx = ToolCtx {
        files: &files,
        ..rig.ctx()
    };
    let tools = all();
    let tool = tools.iter().find(|each| each.name() == "Read").unwrap();
    let input = args(r#"{"file_path":"swapped/r.md"}"#);
    assert_eq!(tool.declared(&ctx, &input), ["/elsewhere/r.md"]);
    files.swapped.store(false, Ordering::SeqCst);
    let read = tool.run(&ctx, &input).unwrap();
    assert!(read.contains("judged") && !read.contains("asked"), "{read}");
    let whole = tool.run_whole(&ctx, &input).unwrap();
    assert_eq!(whole.text, "judged");
}
